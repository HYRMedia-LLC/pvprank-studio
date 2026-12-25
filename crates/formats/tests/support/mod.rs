//! Random cases for property tests. The same seed always gives the same cases.

use std::panic::{AssertUnwindSafe, catch_unwind};

/// A source of choices: new random ones, or the choices of a failed case.
pub struct Random {
    state: u64,
    replay: Option<Vec<usize>>,
    choices: Vec<usize>,
}

impl Random {
    pub fn new(seed: u64) -> Self {
        Random {
            state: seed,
            replay: None,
            choices: vec![],
        }
    }

    pub fn below(&mut self, n: usize) -> usize {
        let choice = if let Some(choices) = &self.replay {
            let choice = choices.get(self.choices.len()).copied();
            choice.unwrap_or(0).min(n - 1)
        } else {
            self.state ^= self.state << 13;
            self.state ^= self.state >> 7;
            self.state ^= self.state << 17;
            (self.state >> 11) as usize % n
        };
        self.choices.push(choice);
        choice
    }
}

/// Runs `case` with the seeds from 1 to `cases`. For a failure, it finds a case with fewer and
/// lower choices that also fails, and runs that case last.
pub fn check(cases: u64, case: impl Fn(&mut Random)) {
    let fails = |random: &mut Random| catch_unwind(AssertUnwindSafe(|| case(random))).is_err();
    let replay = |choices: &[usize]| Random {
        replay: Some(choices.to_vec()),
        ..Random::new(0)
    };
    for seed in 1..=cases {
        // Two low seeds would have the same first choices.
        let mut random = Random::new(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15));
        if !fails(&mut random) {
            continue;
        }
        let mut least = random.choices;
        loop {
            let next = smaller(&least).find(|choices| fails(&mut replay(choices)));
            let Some(next) = next else { break };
            least = next;
        }
        eprintln!("seed {seed}, the smallest failed case has the choices {least:?}");
        case(&mut replay(&least));
        unreachable!("the smallest case failed before");
    }
}

/// The choices without a part of them, then with one lower choice.
fn smaller(choices: &[usize]) -> impl Iterator<Item = Vec<usize>> {
    let n = choices.len();
    let sizes = std::iter::successors(Some(n), |size| Some(size / 2)).take_while(|size| *size > 0);
    let parts = sizes.flat_map(move |size| (0..n).step_by(size).map(move |start| (start, size)));
    let shorter = parts
        .map(move |(start, size)| [&choices[..start], &choices[n.min(start + size)..]].concat());
    let lower = (0..n).flat_map(move |i| {
        let old = choices[i];
        let values = [0, old / 2, old.saturating_sub(1)].into_iter();
        values.filter(move |new| *new < old).map(move |new| {
            let mut choices = choices.to_vec();
            choices[i] = new;
            choices
        })
    });
    shorter.chain(lower)
}
