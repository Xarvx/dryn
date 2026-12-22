// SPDX-License-Identifier: Zlib

//! Work that takes time and is done outside the thread of the window: files and their dialogs.

use std::fs;
use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::{Builder, JoinHandle};

use dryn_render::RenderError;
use dryn_render::gpu::Found;
use rfd::AsyncFileDialog;
use winit::event_loop::EventLoopProxy;
use winit::window::Window;

/// Something an app needs from the system.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Job {
    /// Ask the user for a file to open.
    PickOpen,
    /// Ask the user where to save a file.
    PickSave,
    /// Read the text file at a path.
    ReadText(String),
    /// Write a text file, replacing what it had.
    WriteText {
        /// Where.
        path: String,
        /// What.
        text: String,
    },
}

/// What a job gives: a path or a text, nothing if the user cancelled or there is nothing to
/// give, or why it failed.
pub type Answer = Result<Option<String>, String>;

/// A job that ended, with the number the app gave it.
#[derive(Debug)]
pub(crate) struct Done {
    pub(crate) id: u64,
    pub(crate) answer: Answer,
}

/// Something that wakes the window up from another thread.
pub(crate) enum Wake {
    Done(Done),
    Access(accesskit_winit::Event),
    /// The search for a GPU has ended.
    Gpu(Box<Result<Found, RenderError>>),
}

impl From<Done> for Wake {
    fn from(done: Done) -> Self {
        Self::Done(done)
    }
}

impl From<accesskit_winit::Event> for Wake {
    fn from(event: accesskit_winit::Event) -> Self {
        Self::Access(event)
    }
}

/// Reads and writes files one by one, in the order they were asked for, so that two writes to
/// the same file cannot mix.
struct Worker {
    queue: Sender<(u64, Job)>,
    thread: JoinHandle<()>,
}

pub(crate) struct Jobs {
    done: EventLoopProxy<Wake>,
    /// Started with the first file.
    worker: Option<Worker>,
    closing: Arc<AtomicBool>,
}

/// Reads or writes a file.
fn perform(job: Job) -> Answer {
    match job {
        Job::PickOpen | Job::PickSave => Ok(None),
        Job::ReadText(path) => {
            let failed = |why: String| format!("cannot read `{path}`: {why}");
            let bytes = fs::read(&path).map_err(|e| failed(e.to_string()))?;
            let text = String::from_utf8(bytes);
            text.map(Some)
                .map_err(|_| failed("it is not a UTF-8 text".to_owned()))
        }
        Job::WriteText { path, text } => match fs::write(&path, text) {
            Ok(()) => Ok(None),
            Err(e) => Err(format!("cannot write `{path}`: {e}")),
        },
    }
}

fn work(queue: &Receiver<(u64, Job)>, closing: &AtomicBool, done: impl Fn(Done)) {
    for (id, job) in queue {
        // Nobody waits for a text once the window has closed, but what was saved must be.
        if closing.load(Ordering::Relaxed) && matches!(job, Job::ReadText(_)) {
            continue;
        }
        let answer = perform(job);
        done(Done { id, answer });
    }
}

impl Jobs {
    pub(crate) fn new(done: EventLoopProxy<Wake>) -> Self {
        Self {
            done,
            worker: None,
            closing: Arc::default(),
        }
    }

    /// Starts a job. Its answer arrives as an event of the window.
    pub(crate) fn start(&mut self, id: u64, job: Job, window: Option<&Arc<Window>>) {
        let picks = matches!(job, Job::PickOpen | Job::PickSave);
        let started = match job {
            Job::PickOpen | Job::PickSave => self.pick(id, job == Job::PickSave, window),
            _ => self.queue(id, job),
        };
        if let Err(e) = started {
            // A dialog that does not open is like one that is cancelled.
            let answer = if picks { Ok(None) } else { Err(e.to_string()) };
            // It only fails if the window has closed.
            let _ = self.done.send_event(Done { id, answer }.into());
        }
    }

    fn pick(&self, id: u64, save: bool, window: Option<&Arc<Window>>) -> io::Result<()> {
        let mut dialog = AsyncFileDialog::new();
        if let Some(window) = window {
            // It stays above the window, which does not answer until it closes.
            dialog = dialog.set_parent(&**window);
        }
        let done = self.done.clone();
        let wait = move |picked: Option<rfd::FileHandle>| {
            let path = picked.map(|file| file.path().to_string_lossy().into_owned());
            let _ = done.send_event(
                Done {
                    id,
                    answer: Ok(path),
                }
                .into(),
            );
        };
        // The system wants them created here, but waiting for them must not stop the window.
        let thread = Builder::new().name("dryn-dialog".to_owned());
        if save {
            let picked = dialog.save_file();
            thread.spawn(move || wait(pollster::block_on(picked)))?;
        } else {
            let picked = dialog.pick_file();
            thread.spawn(move || wait(pollster::block_on(picked)))?;
        }
        Ok(())
    }

    fn queue(&mut self, id: u64, job: Job) -> io::Result<()> {
        if self.worker.is_none() {
            let (queue, jobs) = channel();
            let (closing, done) = (Arc::clone(&self.closing), self.done.clone());
            let thread = Builder::new()
                .name("dryn-files".to_owned())
                .spawn(move || {
                    work(&jobs, &closing, |answer| {
                        let _ = done.send_event(answer.into());
                    });
                })?;
            self.worker = Some(Worker { queue, thread });
        }
        match &self.worker {
            Some(worker) => worker.queue.send((id, job)).map_err(io::Error::other),
            None => Ok(()),
        }
    }

    /// Waits until everything that was saved is in its file.
    pub(crate) fn finish(&mut self) {
        self.closing.store(true, Ordering::Relaxed);
        if let Some(Worker { queue, thread }) = self.worker.take() {
            drop(queue);
            // If it panicked there is nothing else to wait for.
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    // Tests fail by panicking.
    #![allow(clippy::unwrap_used)]

    use std::cell::RefCell;

    use super::*;

    #[test]
    fn writes_and_reads_in_order() {
        let folder = std::env::temp_dir().join(format!("dryn-jobs-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let path = folder.join("ñ.txt").to_string_lossy().into_owned();
        let write = |text: &str| Job::WriteText {
            path: path.clone(),
            text: text.to_owned(),
        };
        let run = |jobs: Vec<Job>, closing: bool| {
            let (queue, all) = channel();
            for pair in (0..).zip(jobs) {
                queue.send(pair).unwrap();
            }
            drop(queue);
            let answers = RefCell::new(Vec::new());
            work(&all, &AtomicBool::new(closing), |done| {
                answers.borrow_mut().push((done.id, done.answer));
            });
            answers.into_inner()
        };
        let read = || Job::ReadText(path.clone());
        assert_eq!(
            run(
                vec![write("uno, más largo"), write("dos\r\n"), read()],
                false
            ),
            [
                (0, Ok(None)),
                (1, Ok(None)),
                (2, Ok(Some("dos\r\n".to_owned())))
            ]
        );
        // A window that closes still saves.
        assert_eq!(run(vec![read(), write("tres")], true), [(1, Ok(None))]);
        assert_eq!(fs::read_to_string(&path).unwrap(), "tres");

        fs::write(&path, [0xff, 0xfe]).unwrap();
        let missing = Job::ReadText(folder.join("no").to_string_lossy().into_owned());
        let bad = Job::WriteText {
            path: folder.to_string_lossy().into_owned(),
            text: String::new(),
        };
        let answers = run(vec![read(), missing, bad], false);
        fs::remove_dir_all(&folder).unwrap();
        assert!(
            answers[0]
                .1
                .as_ref()
                .unwrap_err()
                .ends_with("it is not a UTF-8 text")
        );
        assert!(
            answers[1]
                .1
                .as_ref()
                .unwrap_err()
                .starts_with("cannot read `")
        );
        assert!(
            answers[2]
                .1
                .as_ref()
                .unwrap_err()
                .starts_with("cannot write `")
        );
    }
}
