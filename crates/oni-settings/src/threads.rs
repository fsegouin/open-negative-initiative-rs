//! Work handed to a thread of its own, done where it was asked when the system refuses one, so what waits on its end
//! never waits for good.

use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{Receiver, SendError, channel};
use std::sync::{Mutex, PoisonError};

/// What a thread is started on.
pub type Work = Box<dyn FnOnce() + Send>;

type Which = Box<dyn Fn(&str) -> bool>;

thread_local! {
    static REFUSED: RefCell<Option<Which>> = const { RefCell::new(None) };
}

/// Whether `work` began on a thread named `name`; one the system refuses drops it undone.
pub fn started(name: &str, work: impl FnOnce() + Send + 'static) -> bool {
    let refused = REFUSED.with_borrow(|r| r.as_ref().is_some_and(|which| which(name)));
    !refused && std::thread::Builder::new().name(name.into()).spawn(work).is_ok()
}

/// `work` on a thread named `name`, else on this one before it returns.
pub fn run<W: FnOnce() + Send + 'static>(name: &str, work: W) {
    if let Err(work) = handed(name, work) {
        here(work);
    }
}

/// `work` handed to a thread named `name`, or back where the system refuses one.
fn handed<W: FnOnce() + Send + 'static>(name: &str, work: W) -> Result<(), W> {
    let (give, take) = channel::<W>();
    started(name, move || {
        if let Ok(work) = take.recv() {
            work();
        }
    });
    // A thread refused dropped its end, which hands the work back.
    give.send(work).map_err(|SendError(work)| work)
}

/// Work that lasts and needs a thread of its own, asked again each time it is needed while the system refuses one.
pub struct Serving {
    name: String,
    waiting: Mutex<Option<Work>>,
}

impl Serving {
    pub fn new(name: &str, work: impl FnOnce() + Send + 'static) -> Serving {
        Serving { name: name.into(), waiting: Mutex::new(Some(Box::new(work))) }
    }

    /// Whether the work has its thread, asked for here where it had none.
    pub fn begun(&self) -> bool {
        let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(work) = waiting.take() {
            *waiting = handed(&self.name, work).err();
        }
        waiting.is_none()
    }
}

/// `work` on this thread, a panic ending it alone, as it would end the thread it was meant for.
pub fn here(work: impl FnOnce()) {
    caught(work);
}

/// What `work` makes, `None` where it panicked, for a caller something else waits on.
pub fn caught<T>(work: impl FnOnce() -> T) -> Option<T> {
    catch_unwind(AssertUnwindSafe(work)).ok()
}

/// `work` on each job in turn until none can come; one that panics ends alone, the next ones done all the same.
pub fn serve<J>(jobs: Receiver<J>, mut work: impl FnMut(J)) {
    for job in jobs {
        here(|| work(job));
    }
}

/// The threads `which` names refused to this one for a check, as a system out of threads refuses them, until the guard drops.
#[doc(hidden)]
pub fn refuse(which: impl Fn(&str) -> bool + 'static) -> Refusing {
    REFUSED.set(Some(Box::new(which)));
    Refusing(std::marker::PhantomData)
}

/// Held by the thread it refuses, never sent to another.
#[doc(hidden)]
pub struct Refusing(std::marker::PhantomData<*const ()>);

impl Drop for Refusing {
    fn drop(&mut self) {
        REFUSED.set(None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread::{ThreadId, current};

    /// Where `run` did its work, `refused` or not, and how many times.
    fn ran(refused: bool) -> Vec<ThreadId> {
        let _refusing = refused.then(|| refuse(|name| name == "check"));
        let (done, at) = channel();
        run("check", move || done.send(current().id()).unwrap());
        at.into_iter().collect()
    }

    #[test]
    fn work_whose_thread_is_refused_is_done_once_where_it_was_asked() {
        assert_eq!(ran(true), [current().id()]);
        let own = ran(false);
        assert!(own.len() == 1 && own[0] != current().id(), "a thread to be had does it, once");
        // Twin: a thread started and no more loses the work it is refused for.
        let _refusing = refuse(|_| true);
        let (done, at) = channel();
        assert!(!started("check", move || done.send(()).unwrap()));
        assert!(at.recv().is_err());
    }

    #[test]
    fn work_that_panics_where_it_was_asked_ends_alone() {
        let _refusing = refuse(|_| true);
        run("check", || panic!("the work fails"));
        // Twin: the same panic outside `run` reaches its caller.
        assert!(catch_unwind(|| panic!("the work fails")).is_err());
    }

    #[test]
    fn work_that_panics_makes_nothing_and_its_caller_goes_on() {
        assert_eq!(caught(|| -> u8 { panic!("the work fails") }), None);
        // Twin: work that ends hands back what it made.
        assert_eq!(caught(|| 7), Some(7));
    }

    #[test]
    fn work_refused_its_thread_begins_once_one_is_to_be_had() {
        let (done, at) = channel();
        let serving = Serving::new("check", move || done.send(current().id()).unwrap());
        let refusing = refuse(|name| name == "check");
        // Twin: while the system refuses it, it is not begun, nor done here.
        assert!(!serving.begun() && !serving.begun() && at.try_recv().is_err());
        drop(refusing);
        assert!(serving.begun() && serving.begun());
        assert!(at.into_iter().all(|on| on != current().id()));
    }

    #[test]
    fn a_job_that_panics_leaves_the_next_ones_done() {
        let jobs = || {
            let (give, take) = channel();
            (1..=3).for_each(|job| give.send(job).unwrap());
            take
        };
        let mut done = Vec::new();
        let mut work = |job| {
            assert_ne!(job, 2, "the second job fails");
            done.push(job);
        };
        serve(jobs(), &mut work);
        // Twin: a bare loop ends on the second.
        assert!(catch_unwind(AssertUnwindSafe(|| jobs().into_iter().for_each(&mut work))).is_err());
        assert_eq!(done, [1, 3, 1]);
    }
}
