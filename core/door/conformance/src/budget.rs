//! A test's time budget, the one rule for every test of a plugin or of the platform that judges wall-clock time. A
//! debug build's clock measures the machine, not the work: rounds left plugins out on it three times on 12 and 13 Dec
//! 2026 (a first page at 316 ms then 1.12 s, a list of 500 models at 393 ms), each under a round's load. So a budget is
//! judged in an optimized build only (`cargo test --release`), on the fastest of three runs, since a busy machine only
//! ever adds to a run's time; a debug build says its time and judges nothing.
use std::time::{Duration, Instant};

/// Runs `work` three times and answers its last result. In an optimized build the fastest run must be under `budget`.
pub fn within<T>(label: &str, budget: Duration, mut work: impl FnMut() -> T) -> T {
    let mut fastest = Duration::MAX;
    let mut done = None;
    for _ in 0..3 {
        let started = Instant::now();
        done = Some(work());
        fastest = fastest.min(started.elapsed());
    }
    judged(label, fastest, budget);
    done.expect("three runs")
}

/// Judges a time measured once, for work that cannot run again as it was (a save changes what the next one finds),
/// or a statistic of many runs (the median of twenty saves): in an optimized build only; a debug build says it.
pub fn judged(label: &str, took: Duration, budget: Duration) {
    eprintln!(
        "{label}: {:.3} ms (budget {budget:?}, judged in release only)",
        took.as_secs_f64() * 1000.
    );
    assert!(
        cfg!(debug_assertions) || took < budget,
        "{label}: {took:?} (budget {budget:?})"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_work_runs_three_times_and_its_last_result_is_answered() {
        let mut runs = 0;
        assert_eq!(
            within("counted", Duration::from_secs(60), || {
                runs += 1;
                runs
            }),
            3
        );
    }

    #[test]
    fn a_debug_build_judges_nothing_and_an_optimized_one_refuses_over_budget() {
        let over = std::panic::catch_unwind(|| {
            within("slow", Duration::ZERO, || {
                std::thread::sleep(Duration::from_millis(1))
            })
        });
        assert_eq!(over.is_err(), !cfg!(debug_assertions));
    }
}
