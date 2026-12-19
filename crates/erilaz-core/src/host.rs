//! The stack the pipeline runs on.
//!
//! The parser, the formatter, the checker and the interpreter all walk the syntax tree
//! by recursion. Nesting is limited to `MAX_NESTING_DEPTH` levels, so that recursion is
//! bounded, but in a debug build one level can cost kilobytes of stack. The limits are
//! sized for a thread with `HOST_STACK_BYTES` of stack, and [`with_host_stack`] is that
//! thread. Every entry point that takes source runs on it, so that no caller needs to
//! know; the functions that take a tree or tokens document that they need it.

use std::any::Any;
use std::fmt;

use crate::diag::Diagnostic;
use crate::limits::HOST_STACK_BYTES;

/// Why [`with_host_stack`] has no result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostFailure {
    /// The operating system refused to start the thread.
    CouldNotStart(String),
    /// The thread ended in a panic. That is a bug in Erilaz, not in the input.
    Panicked,
    /// The work was not there when a thread came for it. That cannot happen; it is
    /// reported, not hidden.
    Lost,
}

impl HostFailure {
    /// The diagnostic for it: an internal error, E6001.
    pub fn diagnostic(self) -> Diagnostic {
        Diagnostic::internal(self.to_string())
    }
}

impl fmt::Display for HostFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HostFailure::CouldNotStart(reason) => {
                write!(
                    f,
                    "the thread of the pipeline could not be started: {reason}"
                )
            }
            HostFailure::Panicked => write!(f, "the thread of the pipeline ended in a panic"),
            HostFailure::Lost => write!(
                f,
                "the work of the pipeline was lost before a thread could run it"
            ),
        }
    }
}

/// Run `f` on a thread with `HOST_STACK_BYTES` of stack, and return what it returns.
///
/// `f` and its result must be `Send`, since they cross into that thread and back. If the
/// operating system refuses a thread that large, one with half and then with a quarter of
/// that stack is tried; a quarter is what the limits are tested against. A thread that
/// still cannot be started, or that panics, is returned as a [`HostFailure`] instead of
/// taking the process down.
pub fn with_host_stack<'a, T, F>(f: F) -> Result<T, HostFailure>
where
    T: Send + 'a,
    F: FnOnce() -> T + Send + 'a,
{
    spawn(
        f,
        [HOST_STACK_BYTES, HOST_STACK_BYTES / 2, HOST_STACK_BYTES / 4],
    )
}

/// [`with_host_stack`] with the stack sizes to try, largest first.
fn spawn<'a, T, F>(f: F, sizes: impl IntoIterator<Item = usize>) -> Result<T, HostFailure>
where
    T: Send + 'a,
    F: FnOnce() -> T + Send + 'a,
{
    // The work waits here until a thread has started. A thread that is refused never
    // takes it, so that the next size can.
    let work = std::sync::Arc::new(std::sync::Mutex::new(Some(f)));
    let mut refused = HostFailure::Lost;
    for bytes in sizes {
        let attempt = std::thread::scope(|scope: &std::thread::Scope<'_, 'a>| {
            let work = std::sync::Arc::clone(&work);
            let started = std::thread::Builder::new()
                .name("erilaz".to_string())
                .stack_size(bytes)
                .spawn_scoped(scope, move || {
                    let taken = work
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .take();
                    taken.map_or(Err(HostFailure::Lost), |f| Ok(f()))
                });
            match started {
                Ok(handle) => handle.join(),
                Err(reason) => Err(Box::new(reason) as Box<dyn Any + Send>),
            }
        });
        match attempt {
            Ok(Ok(value)) => return Ok(value),
            Ok(Err(failure)) => return Err(failure),
            Err(payload) => match payload.downcast::<std::io::Error>() {
                Ok(reason) => refused = HostFailure::CouldNotStart(reason.to_string()),
                Err(_) => return Err(HostFailure::Panicked),
            },
        }
    }
    Err(refused)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_on_the_named_thread() {
        let name = with_host_stack(|| std::thread::current().name().map(str::to_string)).unwrap();
        assert_eq!(name.as_deref(), Some("erilaz"));
    }

    #[test]
    fn recursion_that_would_overflow_a_small_stack_fits() {
        fn descend(n: u32, bytes: &[u8; 4096]) -> u32 {
            if n == 0 {
                return bytes
                    .iter()
                    .fold(0u32, |a, b| a.wrapping_add(u32::from(*b)));
            }
            // each frame keeps its own 4 KiB on the stack until the call returns
            let own = [0u8; 4096];
            let sum = descend(n.saturating_sub(1), &own);
            sum.wrapping_add(std::hint::black_box(&own)[0].into())
        }
        // 600 frames of 4 KiB are 2.4 MiB: more than the 2 MiB of a default thread
        let total = with_host_stack(|| descend(600, &[0u8; 4096])).unwrap();
        assert_eq!(total, 0);
    }

    #[test]
    fn a_panic_inside_is_returned_not_propagated() {
        let result = std::panic::catch_unwind(|| {
            let previous = std::panic::take_hook();
            std::panic::set_hook(Box::new(|_| {}));
            let outcome = with_host_stack(|| -> u8 { panic!("a bug in Erilaz") });
            std::panic::set_hook(previous);
            outcome
        })
        .unwrap();
        assert_eq!(result, Err(HostFailure::Panicked));
        assert_eq!(
            HostFailure::CouldNotStart("Resource temporarily unavailable".to_string()).to_string(),
            "the thread of the pipeline could not be started: Resource temporarily unavailable"
        );
        assert_eq!(HostFailure::Panicked.diagnostic().code, crate::Code::E6001);
    }

    #[test]
    fn a_stack_the_system_refuses_falls_back_to_a_smaller_one() {
        // no system can reserve `usize::MAX` bytes of stack
        let name = spawn(
            || std::thread::current().name().map(str::to_string),
            [usize::MAX, HOST_STACK_BYTES / 4],
        )
        .unwrap();
        assert_eq!(name.as_deref(), Some("erilaz"));
        // the work runs exactly once, on the thread that did start
        let count = std::sync::atomic::AtomicU32::new(0);
        let seen = spawn(
            || count.fetch_add(1, std::sync::atomic::Ordering::SeqCst),
            [usize::MAX, HOST_STACK_BYTES / 4],
        )
        .unwrap();
        assert_eq!(
            (seen, count.load(std::sync::atomic::Ordering::SeqCst)),
            (0, 1)
        );
        // when every size is refused, the reason of the last one is returned
        let failure = spawn(|| 1u8, [usize::MAX, usize::MAX]).unwrap_err();
        assert!(
            matches!(failure, HostFailure::CouldNotStart(ref reason) if !reason.is_empty()),
            "{failure:?}"
        );
        assert_eq!(failure.diagnostic().code, crate::Code::E6001);
    }
}
