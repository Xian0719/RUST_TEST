use tiny_http::{Header, Method, Response, Server, StatusCode};

const EMPTY_BOARD: &str = "---------";

fn main() {
    let server = Server::http("127.0.0.1:3000").expect("bind failed");
    println!("http://127.0.0.1:3000 で待ち受けています（Ctrl+C で終了）");

    for request in server.incoming_requests() {
        let url = request.url();
        let path = url.split('?').next().unwrap_or("/");
        let query = url.split('?').nth(1);

        let response = match (request.method(), path) {
            (Method::Get, "/") | (Method::Get, "/play") => game_page(query),
            (Method::Get, "/health") => Response::from_string(r#"{"status":"ok","service":"hello_rust"}"#)
                .with_header(Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]).unwrap()),
            _ => Response::from_string("Not Found").with_status_code(StatusCode(404)),
        };

        let _ = request.respond(response);
    }
}

fn game_page(query: Option<&str>) -> Response<std::io::Cursor<Vec<u8>>> {
    let board = parse_board(param_from_query(query, "b"));
    let board = apply_computer_turn(board);
    let html = render_game(&board);
    Response::from_string(html).with_header(
        Header::from_bytes(&b"Content-Type"[..], &b"text/html; charset=utf-8"[..]).unwrap(),
    )
}

/// 人間が X の手を入れた直後の盤面で、O（コンピュータ）の番なら最善手を打つ。
fn apply_computer_turn(mut board: String) -> String {
    while !game_over(&board) && current_player(&board) == 'O' {
        let Some(i) = best_move_o(&board) else {
            break;
        };
        let Some(nb) = apply_move(&board, i, 'O') else {
            break;
        };
        board = nb;
    }
    board
}

fn minimax(board: &str, is_o_turn: bool) -> i32 {
    if let Some(w) = winner(board) {
        return match w {
            'O' => 10,
            'X' => -10,
            _ => 0,
        };
    }
    if is_draw(board) {
        return 0;
    }
    if is_o_turn {
        let mut best = i32::MIN;
        for i in 0..9 {
            if board.chars().nth(i) == Some('-') {
                if let Some(nb) = apply_move(board, i, 'O') {
                    best = best.max(minimax(&nb, false));
                }
            }
        }
        best
    } else {
        let mut best = i32::MAX;
        for i in 0..9 {
            if board.chars().nth(i) == Some('-') {
                if let Some(nb) = apply_move(board, i, 'X') {
                    best = best.min(minimax(&nb, true));
                }
            }
        }
        best
    }
}

fn best_move_o(board: &str) -> Option<usize> {
    let mut best_score = i32::MIN;
    let mut best_idx = None;
    for i in 0..9 {
        if board.chars().nth(i) == Some('-') {
            if let Some(nb) = apply_move(board, i, 'O') {
                let score = minimax(&nb, false);
                if score > best_score {
                    best_score = score;
                    best_idx = Some(i);
                }
            }
        }
    }
    best_idx
}

fn param_from_query<'a>(query: Option<&'a str>, key: &str) -> Option<&'a str> {
    let q = query?;
    for pair in q.split('&') {
        let mut it = pair.splitn(2, '=');
        let k = it.next()?;
        if k == key {
            return it.next();
        }
    }
    None
}

fn parse_board(param: Option<&str>) -> String {
    let Some(s) = param else {
        return EMPTY_BOARD.to_string();
    };
    if s.len() != 9 || !s.chars().all(|c| c == '-' || c == 'X' || c == 'O') {
        return EMPTY_BOARD.to_string();
    }
    let (x, o) = count_marks(s);
    if !((x == o || x == o + 1) && x <= 5 && o <= 5) {
        return EMPTY_BOARD.to_string();
    }
    s.to_string()
}

fn count_marks(b: &str) -> (usize, usize) {
    let x = b.chars().filter(|&c| c == 'X').count();
    let o = b.chars().filter(|&c| c == 'O').count();
    (x, o)
}

fn current_player(b: &str) -> char {
    let (x, o) = count_marks(b);
    if x == o {
        'X'
    } else {
        'O'
    }
}

fn winner(b: &str) -> Option<char> {
    let bytes = b.as_bytes();
    const LINES: [[usize; 3]; 8] = [
        [0, 1, 2],
        [3, 4, 5],
        [6, 7, 8],
        [0, 3, 6],
        [1, 4, 7],
        [2, 5, 8],
        [0, 4, 8],
        [2, 4, 6],
    ];
    for line in &LINES {
        let c = bytes[line[0]];
        if c != b'-' && c == bytes[line[1]] && c == bytes[line[2]] {
            return Some(c as char);
        }
    }
    None
}

fn is_draw(b: &str) -> bool {
    !b.contains('-') && winner(b).is_none()
}

fn game_over(b: &str) -> bool {
    winner(b).is_some() || is_draw(b)
}

fn apply_move(b: &str, idx: usize, player: char) -> Option<String> {
    let mut v: Vec<char> = b.chars().collect();
    if idx >= 9 || v[idx] != '-' {
        return None;
    }
    v[idx] = player;
    Some(v.into_iter().collect())
}

fn render_game(board: &str) -> String {
    let w = winner(board);
    let over = game_over(board);
    let status = if let Some(c) = w {
        match c {
            'X' => "あなたの勝ち！".to_string(),
            'O' => "コンピュータの勝ち".to_string(),
            _ => format!("勝者: {c}"),
        }
    } else if is_draw(board) {
        "引き分け".to_string()
    } else {
        "あなたの番（先手・X）。空きマスを選んでください。".to_string()
    };

    let mut rows = String::new();
    for row in 0..3 {
        rows.push_str("<tr>");
        for col in 0..3 {
            let i = row * 3 + col;
            let ch = board.chars().nth(i).unwrap_or('-');
            let human_turn = !over && current_player(board) == 'X';
            let cell = if ch == '-' && human_turn {
                if let Some(next) = apply_move(board, i, 'X') {
                    format!(
                        r#"<td><a class="cell empty" href="/play?b={}">置く</a></td>"#,
                        escape_attr(&next)
                    )
                } else {
                    format!("<td><span class=\"cell\">-</span></td>")
                }
            } else {
                format!("<td><span class=\"cell mark\">{ch}</span></td>")
            };
            rows.push_str(&cell);
        }
        rows.push_str("</tr>");
    }

    format!(
        r#"<!DOCTYPE html>
<html lang="ja">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>三目並べ vs コンピュータ</title>
  <style>
    body {{ font-family: system-ui, sans-serif; max-width: 28rem; margin: 2rem auto; padding: 0 1rem; }}
    h1 {{ font-size: 1.35rem; }}
    .legend {{ margin: 0.5rem 0 1rem; font-size: 0.9rem; color: #444; }}
    .status {{ margin: 1rem 0; font-weight: 600; }}
    table {{ border-collapse: collapse; margin: 1rem 0; width: 100%; max-width: 18rem; }}
    td {{ border: 2px solid #333; width: 33.33%; aspect-ratio: 1; text-align: center; vertical-align: middle; padding: 0; }}
    .cell {{ display: flex; align-items: center; justify-content: center; width: 100%; height: 100%; min-height: 4rem; box-sizing: border-box; }}
    a.cell.empty {{ color: #0b57d0; text-decoration: none; font-size: 0.9rem; }}
    a.cell.empty:hover {{ background: #e8f0fe; }}
    .mark {{ font-size: 2rem; font-weight: 700; }}
    .tools {{ margin-top: 1.25rem; }}
    .tools a {{ color: #0b57d0; }}
  </style>
</head>
<body>
  <h1>三目並べ vs コンピュータ</h1>
  <p class="legend">あなたは <strong>X</strong>（先手）、コンピュータは <strong>O</strong>（後手）です。</p>
  <p class="status">{status}</p>
  <table>
    {rows}
  </table>
  <p class="tools"><a href="/play">新しい対局</a></p>
</body>
</html>"#,
        status = status,
        rows = rows,
    )
}

fn escape_attr(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '&' => "&amp;".to_string(),
            '"' => "&quot;".to_string(),
            '<' => "&lt;".to_string(),
            _ => c.to_string(),
        })
        .collect()
}
