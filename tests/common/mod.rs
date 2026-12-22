//! Run a command on a pseudo-terminal, for behaviour that depends on one.

use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::process::{Child, Command, ExitStatus};
use std::time::Duration;

/// A child process whose stdin, stdout and stderr are one terminal.
pub struct Terminal {
    pub child: Child,
    screen: File,
    /// Held open so that no output is lost when the child exits.
    _child_side: OwnedFd,
    shown: Vec<u8>,
}

impl Terminal {
    pub fn spawn(command: &mut Command) -> Self {
        let (mut ours, mut theirs) = (-1, -1);
        let null = std::ptr::null_mut();
        // SAFETY: both descriptors are valid out-pointers; the rest may be null.
        let opened = unsafe { libc::openpty(&mut ours, &mut theirs, null, null as _, null as _) };
        assert_eq!(opened, 0, "openpty failed");
        // SAFETY: openpty succeeded, so both descriptors are open and ours.
        let (screen, theirs) = unsafe { (File::from_raw_fd(ours), OwnedFd::from_raw_fd(theirs)) };
        for fd in [screen.as_raw_fd(), theirs.as_raw_fd()] {
            // SAFETY: plain flag changes on descriptors we own. Children of
            // other tests must not inherit them.
            unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) };
        }
        // SAFETY: as above. Reads must not block while the child is silent.
        unsafe { libc::fcntl(screen.as_raw_fd(), libc::F_SETFL, libc::O_NONBLOCK) };

        command
            .stdin(theirs.try_clone().unwrap())
            .stdout(theirs.try_clone().unwrap())
            .stderr(theirs.try_clone().unwrap());
        // Another test forking while a program was copied can leave it "busy".
        let child = loop {
            match command.spawn() {
                Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy => pause(),
                other => break other.unwrap(),
            }
        };
        Terminal {
            child,
            screen,
            _child_side: theirs,
            shown: Vec::new(),
        }
    }

    pub fn type_in(&mut self, text: &str) {
        self.screen.write_all(text.as_bytes()).unwrap();
    }

    /// Everything shown so far.
    pub fn shown(&mut self) -> String {
        let mut buffer = [0; 4096];
        while let Ok(n @ 1..) = self.screen.read(&mut buffer) {
            self.shown.extend_from_slice(&buffer[..n]);
        }
        String::from_utf8_lossy(&self.shown).replace("\r\n", "\n")
    }

    pub fn wait(mut self) -> (ExitStatus, String) {
        loop {
            // Keep reading: a full terminal buffer would block the child.
            self.shown();
            if let Some(status) = self.child.try_wait().unwrap() {
                return (status, self.shown());
            }
            pause();
        }
    }
}

pub fn pause() {
    std::thread::sleep(Duration::from_millis(10));
}

/// Run to completion, typing `input`. Returns the status and all output.
pub fn on_terminal(command: &mut Command, input: &str) -> (ExitStatus, String) {
    let mut terminal = Terminal::spawn(command);
    terminal.type_in(input);
    terminal.wait()
}
