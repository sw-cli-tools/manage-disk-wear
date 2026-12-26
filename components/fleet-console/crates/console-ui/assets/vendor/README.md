# Vendored files

Third-party files served by the fleet console, copied unmodified
from the npm registry except that the trailing `sourceMappingURL`
comment line was removed (the source maps are not vendored).

| File | Package | Version | License |
| --- | --- | --- | --- |
| `xterm.js`, `xterm.css` | `@xterm/xterm` (`lib/xterm.js`, `css/xterm.css`) | 6.0.0 | MIT, see `LICENSE-xterm` |
| `addon-fit.js` | `@xterm/addon-fit` (`lib/addon-fit.js`) | 0.11.0 | MIT, same license text |

To update: download the package tarballs from
`registry.npmjs.org`, copy the same three files, delete the
`sourceMappingURL` line, and update the versions here. Then open
the Terminal view in a browser: these files have no tests here.
