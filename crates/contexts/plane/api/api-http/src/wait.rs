// SPDX-License-Identifier: Apache-2.0
//! A wait's length, as its route's one parameter gives it: `seconds`, a whole number from 0 to
//! 300, in the store's seconds; where it gives none, the machine's own, 60. 0 is a length like any
//! other, answered at once, and never taken as none.

/// The longest a wait is held, in seconds: a longer one is refused as malformed.
pub(crate) const LONGEST: u64 = 300;

/// The route's one parameter.
const SECONDS: &str = "seconds";

/// Returns the length of a wait that `query`, its route's query, gives: none where it gives no
/// `seconds`.
///
/// # Errors
///
/// What the reader says of a query that names another parameter, names `seconds` twice, or gives
/// it no whole number from 0 to 300.
pub(crate) fn seconds(query: Option<&str>) -> Result<Option<u64>, String> {
    let Some(query) = query.filter(|query| !query.is_empty()) else {
        return Ok(None);
    };
    let mut given = None;
    for pair in query.split('&') {
        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
        if name != SECONDS {
            return Err(format!(
                "the route of waits takes one parameter, `{SECONDS}`, and no other"
            ));
        }
        if given.is_some() {
            return Err(format!("the parameter `{SECONDS}` is given twice"));
        }
        given = Some(value);
    }
    let Some(value) = given else {
        return Ok(None);
    };
    let length = (value.bytes().all(|byte| byte.is_ascii_digit()) && !value.is_empty())
        .then(|| value.parse::<u64>().ok())
        .flatten()
        .filter(|length| *length <= LONGEST);
    length.map(Some).ok_or_else(|| {
        format!("`{SECONDS}` is a whole number of seconds from 0 to {LONGEST}, not `{value}`")
    })
}

#[cfg(test)]
mod tests {
    use super::seconds;

    /// A wait's length is its `seconds`, 0 among them, or none where the query gives none.
    ///
    /// Scenario: queries: none; empty; `seconds=0`; `seconds=60`; `seconds=300`; `seconds=301`;
    /// `seconds=` with no value; `seconds=-1`; `seconds=1.5`; `seconds` twice; another parameter;
    /// and `seconds` past the largest whole number.
    ///
    /// Expected behavior:
    /// - none and the empty query give none;
    /// - 0, 60 and 300 give themselves, 0 never taken as none;
    /// - every other is refused, naming `seconds`.
    #[test]
    fn a_wait_s_length_is_its_seconds_0_among_them_or_none_where_none_is_given() {
        let given = [
            None,
            Some(""),
            Some("seconds=0"),
            Some("seconds=60"),
            Some("seconds=300"),
        ]
        .map(seconds);
        let refused = [
            "seconds=301",
            "seconds=",
            "seconds=-1",
            "seconds=1.5",
            "seconds=5&seconds=6",
            "deadline=5",
            "seconds=99999999999999999999",
        ]
        .map(|query| seconds(Some(query)));

        assert_eq!(
            given,
            [Ok(None), Ok(None), Ok(Some(0)), Ok(Some(60)), Ok(Some(300))]
        );
        for said in refused {
            assert!(
                said.as_ref().is_err_and(|said| said.contains("`seconds`")),
                "{said:?}"
            );
        }
    }
}
