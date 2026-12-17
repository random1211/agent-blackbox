use crate::rules::{Flag, Severity};

pub fn score(flags: &[Flag]) -> u32 {
    let lost: u32 = flags
        .iter()
        .map(|flag| match flag.severity {
            Severity::Critical => 30,
            Severity::High => 15,
            Severity::Medium => 8,
            Severity::Low => 5,
        })
        .sum();

    100u32.saturating_sub(lost)
}

pub fn grade(score: u32) -> char {
    match score {
        90.. => 'A',
        80.. => 'B',
        65.. => 'C',
        50.. => 'D',
        _ => 'F',
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grade_boundaries() {
        assert_eq!(score(&[]), 100);
        assert_eq!(grade(90), 'A');
        assert_eq!(grade(89), 'B');
        assert_eq!(grade(0), 'F');
    }
}
