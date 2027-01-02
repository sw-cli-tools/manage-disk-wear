//! Days until the node's TLS certificate expires.

use catalog_types::{Indicator, Level};
use node_status::judge::{gray, judge, limits_text, measured};
use node_status::rules::Rules;

use crate::host::limits;

/// `not_after` is the certificate's last valid second (Unix
/// time), or why it could not be read; `None` for a node that
/// does not serve TLS, which has no certificate to expire.
pub fn indicator(
    not_after: Option<&Result<i64, String>>,
    now_unix: i64,
    rules: &Rules,
) -> Option<Indicator> {
    let (id, label, subject) = ("certificate", "TLS certificate", "node manager");
    Some(match not_after? {
        Err(why) => gray(id, label, subject, why),
        Ok(end) => {
            let limits = limits(rules, |t| t.certificate);
            let days = (end - now_unix) as f64 / 86_400.0;
            let (level, text) = match days {
                d if d < 0.0 => (Level::Red, format!("expired {:.0} days ago", -d)),
                d if d < 1.0 => (judge(d, limits), "expires within a day".to_string()),
                d => (judge(d, limits), format!("expires in {d:.0} days")),
            };
            let mut made = measured(id, label, subject, level, days, text);
            made.limits = Some(limits_text(limits, " days"));
            made
        }
    })
}
