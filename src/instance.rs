//! One window for each data folder: starting the app again shows the window that is already open.
use std::fs::{File, TryLockError};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::time::Duration;

use futures_channel::mpsc::{UnboundedReceiver, unbounded};

use crate::fail::Res;
use crate::paths::{Paths, write_atomic};

/// Gets a message each time the app was started again.
pub type Asked = UnboundedReceiver<()>;

/// `None` when the app is already open: its window was asked to show itself.
///
/// The first one keeps `app.lock` locked while it lives, and writes in `app.port` where it listens on this computer.
pub fn first(paths: &Paths) -> Res<Option<Asked>> {
    paths.create()?;
    let port_file = paths.data.join("app.port");
    let lock = File::create(paths.data.join("app.lock"))?;
    match lock.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => {
            ask(|| std::fs::read_to_string(&port_file).ok()?.parse().ok());
            return Ok(None);
        }
        Err(TryLockError::Error(e)) => return Err(e.into()),
    }
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    write_atomic(&port_file, listener.local_addr()?.port().to_string().as_bytes())?;
    let (tell, asked) = unbounded();
    std::thread::spawn(move || {
        let _lock = lock; // until the app ends
        for _ in listener.incoming() {
            if tell.unbounded_send(()).is_err() { std::thread::park() }
        }
    });
    Ok(Some(asked))
}

/// The other one may just be starting: try for two seconds.
fn ask(port: impl Fn() -> Option<u16>) {
    allow_focus();
    for _ in 0..20 {
        let done = port().is_some_and(|p| TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, p)), Duration::from_millis(500)).is_ok());
        if done { return; }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Windows lets a program come to the front only when the program in front allows it.
fn allow_focus() {
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn AllowSetForegroundWindow(process: u32) -> i32;
        }
        const ANY: u32 = u32::MAX;
        // SAFETY: a plain call with no pointers
        unsafe { AllowSetForegroundWindow(ANY) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_second_one_asks_the_first() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::new(dir.path().to_owned());
        let mut asked = first(&paths).unwrap().expect("nothing is open yet");
        assert!(asked.try_recv().is_err());
        assert!(first(&paths).unwrap().is_none());
        std::thread::sleep(Duration::from_millis(200));
        assert!(asked.try_recv().is_ok());
    }
}
