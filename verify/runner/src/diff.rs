/// The first line where two traces part, counted from 1; `None` on a side that ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Difference<'a> {
    pub line: usize,
    pub left: Option<&'a str>,
    pub right: Option<&'a str>,
}

pub fn first_difference<'a>(left: &'a str, right: &'a str) -> Option<Difference<'a>> {
    let mut left_lines = left.lines();
    let mut right_lines = right.lines();
    let mut line = 1;
    loop {
        let pair = (left_lines.next(), right_lines.next());
        match pair {
            (None, None) => return None,
            (Some(a), Some(b)) if a == b => line += 1,
            (left, right) => return Some(Difference { line, left, right }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_traces_have_no_difference() {
        assert_eq!(first_difference("a\nb\n", "a\nb\n"), None);
    }

    #[test]
    fn reports_the_first_line_that_differs() {
        let difference = first_difference("a\nb\nc\n", "a\nx\nc\n").unwrap();
        assert_eq!(difference, Difference { line: 2, left: Some("b"), right: Some("x") });
    }

    #[test]
    fn reports_a_trace_cut_short() {
        let difference = first_difference("a\nb\n", "a\n").unwrap();
        assert_eq!(difference, Difference { line: 2, left: Some("b"), right: None });
    }
}
