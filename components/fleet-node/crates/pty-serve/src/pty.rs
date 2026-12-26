//! Start a program on a PTY. Reading and writing a PTY blocks, so
//! each direction gets its own thread; there is exactly one writer
//! thread per PTY, so input never interleaves (PTY-4).

use std::io::{Read, Write};

use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};

use crate::command::Launch;

/// A running program and both ends of its terminal.
pub struct Pty {
    /// The PTY master: resize goes here.
    pub master: Box<dyn MasterPty + Send>,
    /// The program.
    pub child: Box<dyn Child + Send + Sync>,
    /// What the program printed; closes when it ends.
    pub output: tokio::sync::mpsc::Receiver<Vec<u8>>,
    /// What to type into it.
    pub input: std::sync::mpsc::Sender<Vec<u8>>,
}

/// A terminal size within sane bounds.
pub fn size(cols: u16, rows: u16) -> PtySize {
    PtySize {
        cols: cols.clamp(2, 500),
        rows: rows.clamp(2, 300),
        pixel_width: 0,
        pixel_height: 0,
    }
}

/// Start `launch` on a new PTY of the given size.
pub fn spawn(launch: &Launch, cols: u16, rows: u16) -> Result<Pty, String> {
    let failed = |what: &str, e: &dyn std::fmt::Display| {
        format!("cannot {what} {}: {e}", launch.program.display())
    };
    let pair = native_pty_system()
        .openpty(size(cols, rows))
        .map_err(|e| failed("open a terminal for", &e))?;
    let mut command = CommandBuilder::new(&launch.program);
    command.args(&launch.args);
    command.cwd(&launch.cwd);
    command.env("TERM", "xterm-256color");
    // A node manager started inside tmux must not hand its own
    // session to the terminals it serves.
    command.env_remove("TMUX");
    let child = pair
        .slave
        .spawn_command(command)
        .map_err(|e| failed("start", &e))?;
    drop(pair.slave);
    let reader = pair
        .master
        .try_clone_reader()
        .map_err(|e| failed("read from", &e))?;
    let writer = pair
        .master
        .take_writer()
        .map_err(|e| failed("write to", &e))?;
    let (output_tx, output) = tokio::sync::mpsc::channel(64);
    let (input, input_rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || read_loop(reader, output_tx));
    std::thread::spawn(move || write_loop(writer, input_rx));
    Ok(Pty {
        master: pair.master,
        child,
        output,
        input,
    })
}

/// Forward program output until it ends or nobody listens.
fn read_loop(mut reader: Box<dyn Read + Send>, output: tokio::sync::mpsc::Sender<Vec<u8>>) {
    let mut buffer = [0u8; 8192];
    loop {
        match reader.read(&mut buffer) {
            Ok(0) | Err(_) => return,
            Ok(n) => {
                if output.blocking_send(buffer[..n].to_vec()).is_err() {
                    return;
                }
            }
        }
    }
}

/// The single writer of a PTY: type each chunk in arrival order.
fn write_loop(mut writer: Box<dyn Write + Send>, input: std::sync::mpsc::Receiver<Vec<u8>>) {
    for chunk in input {
        if writer
            .write_all(&chunk)
            .and_then(|()| writer.flush())
            .is_err()
        {
            return;
        }
    }
}
