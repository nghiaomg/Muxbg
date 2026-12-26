use muxbg_proto::request::Request;
use muxbg_proto::response::Response;
use muxbg_state::paths;
use unicode_width::UnicodeWidthStr;

use crate::cli::ListArgs;

pub fn run(args: ListArgs) -> anyhow::Result<()> {
    let socket = args.socket.unwrap_or_else(paths::control_socket);
    match muxbg_client::request::send(&socket, Request::ListSessions) {
        Ok(Response::Sessions(sessions)) => {
            if sessions.is_empty() {
                println!("no sessions");
                return Ok(());
            }
            let rows = sessions
                .into_iter()
                .map(|session| {
                    vec![
                        session.id.to_string(),
                        session.name,
                        session.windows.to_string(),
                        session.panes.to_string(),
                        session.attached.to_string(),
                    ]
                })
                .collect::<Vec<_>>();
            print!(
                "{}",
                format_table(&["ID", "NAME", "WINDOWS", "PANES", "ATTACHED"], &rows)
            );
            Ok(())
        }
        Ok(Response::Error { message }) => anyhow::bail!(message),
        Ok(other) => anyhow::bail!("unexpected response: {other:?}"),
        Err(_) => {
            println!("no server running at {}", socket.display());
            Ok(())
        }
    }
}

fn format_table(headers: &[&str], rows: &[Vec<String>]) -> String {
    let mut widths: Vec<usize> = headers.iter().map(|header| header.width()).collect();
    for row in rows {
        for (index, cell) in row.iter().enumerate() {
            if index < widths.len() {
                widths[index] = widths[index].max(cell.width());
            }
        }
    }
    let mut output = String::new();
    push_row(
        &mut output,
        &headers
            .iter()
            .map(|header| header.to_string())
            .collect::<Vec<_>>(),
        &widths,
    );
    push_row(
        &mut output,
        &widths
            .iter()
            .map(|width| "-".repeat(*width))
            .collect::<Vec<_>>(),
        &widths,
    );
    for row in rows {
        push_row(&mut output, row, &widths);
    }
    output
}

fn push_row(output: &mut String, cells: &[String], widths: &[usize]) {
    for (index, cell) in cells.iter().enumerate() {
        if index > 0 {
            output.push_str("  ");
        }
        output.push_str(cell);
        let padding = widths
            .get(index)
            .copied()
            .unwrap_or(0)
            .saturating_sub(cell.width());
        for _ in 0..padding {
            output.push(' ');
        }
    }
    while output.ends_with(' ') {
        output.pop();
    }
    output.push('\n');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_aligns_columns() {
        let table = format_table(
            &["ID", "NAME"],
            &[
                vec!["0".to_string(), "main".to_string()],
                vec!["10".to_string(), "x".to_string()],
            ],
        );
        let lines: Vec<&str> = table.lines().collect();
        assert_eq!(lines[0], "ID  NAME");
        assert_eq!(lines[1], "--  ----");
        assert_eq!(lines[2], "0   main");
        assert_eq!(lines[3], "10  x");
    }

    #[test]
    fn accented_and_wide_names_stay_aligned() {
        let table = format_table(
            &["NAME", "PANES"],
            &[
                vec!["công việc".to_string(), "1".to_string()],
                vec!["\u{65e5}\u{672c}".to_string(), "2".to_string()],
            ],
        );
        let lines: Vec<&str> = table.lines().collect();
        assert_eq!(lines[2], "công việc  1");
        assert_eq!(lines[3], "\u{65e5}\u{672c}       2");
    }

    #[test]
    fn table_without_rows_has_header_only() {
        let table = format_table(&["ID", "NAME"], &[]);
        let lines: Vec<&str> = table.lines().collect();
        assert_eq!(lines, vec!["ID  NAME", "--  ----"]);
    }

    #[test]
    fn table_handles_ragged_rows() {
        let table = format_table(
            &["A", "B"],
            &[
                vec!["1".to_string()],
                vec!["2".to_string(), "3".to_string()],
            ],
        );
        assert!(table.contains("1\n"));
        assert!(table.contains("2  3"));
    }
}
