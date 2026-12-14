use crate::http::{Connection, Response};
use crate::sync::{Account, Client, RemoteError, Tokens};
use crate::web_agent::web_agent;
use std::io::{ErrorKind, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

pub const BUSY: &str = "HTTP/1.1 429 Too Many Requests\r\nRetry-After: 1\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
pub const BROKEN: &str = "HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";

pub enum Reply {
    Json(&'static str),
    Link(&'static str),
    Raw(&'static str),
    HangUp,
}

pub type Request = (String, String, Vec<u8>);

pub fn refused(status: &str, body: &str) -> Reply {
    let raw = format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
    Reply::Raw(Box::leak(raw.into_boxed_str()))
}

pub fn same(error: &RemoteError, meant: &RemoteError) -> bool {
    std::mem::discriminant(error) == std::mem::discriminant(meant)
}
type Served = (Vec<Request>, TcpListener);

pub fn account(client: Client, directory: &Path) -> Account {
    let tokens = Tokens { access: "token".into(), refresh: String::new(), expires: u64::MAX };
    Account::new(client, web_agent("test"), directory.join("account.json"), tokens).unwrap()
}

pub fn cloud(prefix: &str, authorization: &'static str, replies: Vec<Reply>) -> (&'static str, JoinHandle<Served>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url: &'static str = Box::leak(format!("http://{}{prefix}", listener.local_addr().unwrap()).into_boxed_str());
    let server = thread::spawn(move || {
        let requests = replies.into_iter().map_while(|reply| answer(&listener, authorization, reply)).collect();
        (requests, listener)
    });
    (url, server)
}

fn accept(listener: &TcpListener) -> Option<TcpStream> {
    let deadline = Instant::now() + Duration::from_secs(10);
    listener.set_nonblocking(true).unwrap();
    loop {
        match listener.accept() {
            Ok((stream, _)) => break stream.set_nonblocking(false).ok().map(|()| stream),
            Err(error) if error.kind() == ErrorKind::WouldBlock && Instant::now() < deadline => thread::sleep(Duration::from_millis(1)),
            Err(_) => break None,
        }
    }
}

fn answer(listener: &TcpListener, authorization: &str, reply: Reply) -> Option<Request> {
    let stream = accept(listener)?;
    let mut connection = Connection::new(&stream).unwrap();
    let Ok(head) = connection.read_head() else { panic!("запрос не разобран") };
    let Ok(body) = connection.read_body(&head, 1 << 16) else { panic!("тело запроса не прочитано") };
    assert_eq!(head.header("Authorization"), Some(authorization).filter(|authorization| !authorization.is_empty()));
    match reply {
        Reply::Json(json) => connection.send(&Response::json(json.to_owned()), false).unwrap(),
        Reply::Link(path) => connection.send(&Response::json(format!(r#"{{"href":"http://{}{path}"}}"#, listener.local_addr().unwrap())), false).unwrap(),
        Reply::Raw(raw) => (&stream).write_all(raw.as_bytes()).unwrap(),
        Reply::HangUp => {}
    }
    Some((head.method, head.target, body))
}

pub fn untouched(served: JoinHandle<Served>) -> usize {
    let (requests, listener) = served.join().unwrap();
    listener.set_nonblocking(true).unwrap();
    assert!(listener.accept().is_err(), "лишний повтор");
    requests.len()
}
