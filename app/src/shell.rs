//! Prints pages as plain text, for pipes, scripts and screen readers.

use crate::text::{self, Row, TextStyle};
use crate::view;
use std::io::IsTerminal;

/// The output width, but not less than the minimum required by the layout.
pub fn columns() -> usize {
    width_given().max(24)
}

fn width_given() -> usize {
    unsafe {
        let mut ws: libc::winsize = std::mem::zeroed();
        if libc::ioctl(1, libc::TIOCGWINSZ, &mut ws) == 0 && ws.ws_col > 0 {
            return ws.ws_col as usize;
        }
    }
    std::env::var("COLUMNS")
        .ok()
        .and_then(|c| c.parse().ok())
        .unwrap_or(80)
}

pub fn show(rows: impl IntoIterator<Item = Row>) {
    let look = TextStyle::detect(std::io::stdout().is_terminal());
    let mut out = String::new();
    let width = columns();
    for row in rows.into_iter().flat_map(|row| text::within(row, width)) {
        // Trailing spaces are dropped so that piped output has no invisible padding.
        out += look.paint(&row).trim_end();
        out.push('\n');
    }
    print!("{out}");
}

pub fn page(page: view::Page) {
    show(page.into_iter().map(|l| l.row));
}
