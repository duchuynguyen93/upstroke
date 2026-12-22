//! Which bank to build next: at most one build runs, and only the newest request waits.

use upstroke_sound::Sound;

use crate::settings::Selection;

#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    /// The list entry it was built for.
    pub selection: Selection,
    pub sound: Sound,
    pub rate: u32,
    /// Play a short preview once this sound is installed.
    pub preview: bool,
}

#[derive(Debug, Default)]
pub struct Coalescer {
    busy: bool,
    pending: Option<Job>,
}

impl Coalescer {
    /// Returns the job to start now, if nothing is running.
    pub fn submit(&mut self, mut job: Job) -> Option<Job> {
        if self.busy {
            job.preview |= self.pending.as_ref().is_some_and(|p| p.preview);
            self.pending = Some(job);
            None
        } else {
            self.busy = true;
            Some(job)
        }
    }

    /// Nothing is running or waiting.
    pub fn is_idle(&self) -> bool {
        !self.busy
    }

    /// Whether a newer request is waiting (the running one is already out of date).
    pub fn superseded(&self) -> bool {
        self.pending.is_some()
    }

    /// Hand the preview of an out-of-date job on to the waiting one.
    pub fn keep_preview(&mut self) {
        if let Some(p) = &mut self.pending {
            p.preview = true;
        }
    }

    /// The running job is done: the next one, or idle.
    pub fn next_job(&mut self) -> Option<Job> {
        let next = self.pending.take();
        self.busy = next.is_some();
        next
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(rate: u32, preview: bool) -> Job {
        Job {
            selection: Selection::default(),
            sound: Sound::default(),
            rate,
            preview,
        }
    }

    #[test]
    fn one_running_and_only_the_newest_waiting() {
        let mut c = Coalescer::default();
        assert_eq!(c.submit(job(1, false)), Some(job(1, false)));
        assert_eq!(c.submit(job(2, true)), None);
        assert_eq!(c.submit(job(3, false)), None);
        assert!(c.superseded());
        // The preview asked for by the dropped job is kept.
        assert_eq!(c.next_job(), Some(job(3, true)));
        assert_eq!(c.next_job(), None);
        assert_eq!(c.submit(job(4, false)), Some(job(4, false)));
    }

    #[test]
    fn preview_moves_to_the_waiting_job() {
        let mut c = Coalescer::default();
        c.submit(job(1, true));
        c.submit(job(2, false));
        c.keep_preview();
        assert_eq!(c.next_job(), Some(job(2, true)));
    }
}
