use super::{at, started, ROOT};
use crate::sync::polled::Polled;
use crate::sync::tests::lab::{Fault, Lab, Op};
use crate::sync::webdav::server::{Manner, Server, MAIL, NGINX, SABRE};
use crate::sync::webdav::Webdav;
use crate::sync::{Delta, Remote, RemoteFile, RemoteResult};
use crate::text::content::Content;
use std::io::{self, Write};

pub struct Served {
    pub server: Server,
    pub cloud: Polled<Webdav>,
}

fn served(manner: Manner) -> Served {
    let (server, cloud) = started(manner);
    Served { server, cloud }
}

pub fn mail() -> Served {
    served(MAIL)
}

pub fn nextcloud() -> Served {
    served(SABRE)
}

pub fn nginx() -> Served {
    served(NGINX)
}

impl Remote for Served {
    fn snapshot(&self) -> RemoteResult<(String, Vec<RemoteFile>)> {
        self.cloud.snapshot()
    }

    fn delta(&self, cursor: &str) -> RemoteResult<Option<Delta>> {
        self.cloud.delta(cursor)
    }

    fn changed(&self, cursor: &str) -> RemoteResult<bool> {
        self.cloud.changed(cursor)
    }

    fn download(&self, file: &RemoteFile, out: &mut dyn Write) -> RemoteResult<()> {
        self.cloud.download(file, out)
    }

    fn upload(&self, path: &str, content: &dyn Content, modified: u64, replaces: Option<&RemoteFile>) -> RemoteResult<RemoteFile> {
        self.cloud.upload(path, content, modified, replaces)
    }

    fn delete(&self, file: &RemoteFile) -> RemoteResult<()> {
        self.cloud.delete(file)
    }

    fn find(&self, path: &str) -> RemoteResult<Option<RemoteFile>> {
        self.cloud.find(path)
    }

    fn free(&self) -> RemoteResult<Option<u64>> {
        self.cloud.free()
    }

    fn checksum(&self, content: &dyn Content) -> io::Result<String> {
        self.cloud.checksum(content)
    }
}

impl Lab for Served {
    fn put(&self, path: &str, text: &str) {
        self.server.disk().store(&at(path), text.as_bytes(), None);
    }

    fn text(&self, path: &str) -> Option<String> {
        self.server.disk().text(&at(path))
    }

    fn paths(&self) -> Vec<String> {
        let inside = format!("{ROOT}/");
        self.server.disk().files().into_iter().filter_map(|path| path.strip_prefix(&inside)).map(str::to_owned).collect()
    }

    fn fail(&self, op: Op, path: &str, fault: Fault) {
        let method = match op {
            Op::Any => "",
            Op::List => "PROPFIND",
            Op::Space => "QUOTA",
            Op::Download => "GET",
            Op::Upload => "PUT",
            Op::Delete => "DELETE",
        };
        let status = match fault {
            Fault::Offline => 0,
            Fault::Auth => 401,
            Fault::Refused => 400,
            Fault::Gone => 404,
        };
        self.server.disk().broken.push((method, path.to_owned(), status));
    }

    fn heal(&self) {
        self.server.disk().broken.clear();
    }

    fn leave(&self, free: u64, reported: bool) {
        let mut disk = self.server.disk();
        disk.capacity = Some((disk.used() + free, reported));
    }

    fn attempts(&self) -> usize {
        self.server.disk().count("PUT")
    }
}
