//! The timing of an animated cursor (.ani, a RIFF file).

/// More than any real cursor has.
const MAX_STEPS: u32 = 1000;

/// How long each step is shown, in sixtieths of a second. `None` if `bytes` is not an animated cursor.
pub fn steps(bytes: &[u8]) -> Option<Vec<u32>> {
    if bytes.get(..4)? != b"RIFF" || bytes.get(8..12)? != b"ACON" {
        return None;
    }
    let (mut header, mut rates) = (None, None);
    let mut rest = &bytes[12..];
    while let (Some(kind), Some(len)) = (rest.get(..4), rest.get(4..).and_then(|r| number(r, 0))) {
        let len = len as usize;
        let Some(data) = rest[8..].get(..len) else { break };
        match kind {
            b"anih" => header = Some((number(data, 2)?, number(data, 7)?)),
            b"rate" => rates = Some(data),
            _ => {}
        }
        // (chunks start at even places)
        rest = rest[8..].get(len + len % 2..).unwrap_or_default();
    }
    let (count, each) = header?;
    if !(1..=MAX_STEPS).contains(&count) {
        return None;
    }
    let own = rates.and_then(|r| (0..count as usize).map(|i| number(r, i)).collect());
    Some(own.unwrap_or_else(|| vec![each; count as usize]))
}

/// The `i`th 32-bit number of `bytes`.
fn number(bytes: &[u8], i: usize) -> Option<u32> {
    let four = bytes.get(i * 4..i * 4 + 4)?;
    Some(u32::from_le_bytes(four.try_into().ok()?))
}

/// The step shown at every `tick` milliseconds of one turn of the animation, `max` of them at most.
pub fn at_ticks(steps: &[u32], tick: u32, max: usize) -> Vec<u32> {
    let ms = |sixtieths: u64| sixtieths * 1000 / 60;
    let ends: Vec<u64> = steps
        .iter()
        .scan(0, |end, s| {
            *end += u64::from(*s);
            Some(ms(*end))
        })
        .collect();
    let ticks = ends.last().unwrap_or(&0) / u64::from(tick);
    let ticks = ticks.clamp(1, max as u64);
    (0..ticks)
        .map(|t| ends.iter().position(|end| *end > t * u64::from(tick)).unwrap_or(0) as u32)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ani(count: u32, each: u32, rates: Option<&[u32]>) -> Vec<u8> {
        let mut chunks = Vec::new();
        chunks.extend(b"anih");
        for n in [36, 36, count, count, 0, 0, 0, 0, each, 1] {
            chunks.extend(u32::to_le_bytes(n));
        }
        if let Some(rates) = rates {
            chunks.extend(b"rate");
            chunks.extend((rates.len() as u32 * 4).to_le_bytes());
            rates.iter().for_each(|r| chunks.extend(r.to_le_bytes()));
        }
        let mut out = b"RIFF".to_vec();
        out.extend((chunks.len() as u32 + 4).to_le_bytes());
        out.extend(b"ACON");
        out.extend(chunks);
        out
    }

    #[test]
    fn steps_have_the_common_time_or_their_own() {
        assert_eq!(steps(&ani(3, 10, None)), Some(vec![10, 10, 10]));
        assert_eq!(steps(&ani(3, 10, Some(&[1, 2, 3]))), Some(vec![1, 2, 3]));
    }

    #[test]
    fn a_damaged_file_does_no_harm() {
        assert_eq!(steps(b""), None);
        assert_eq!(steps(b"RIFF\xff\xff\xff\xffACONanih\xff\xff\xff\xff"), None);
        assert_eq!(steps(&ani(u32::MAX, 1, None)), None);
        assert_eq!(steps(&ani(0, 1, None)), None);
        // (fewer times than steps: the common time)
        assert_eq!(steps(&ani(3, 10, Some(&[1]))), Some(vec![10, 10, 10]));
        let whole = ani(3, 10, Some(&[1, 2, 3]));
        (0..whole.len()).for_each(|n| drop(steps(&whole[..n])));
    }

    #[test]
    fn a_turn_keeps_its_length() {
        // 60 steps of a sixtieth: one second, so 10 pictures of 100 ms
        assert_eq!(at_ticks(&[1; 60], 100, 32), [0, 6, 12, 18, 24, 30, 36, 42, 48, 54]);
        // slow steps are shown for several ticks
        assert_eq!(at_ticks(&[12, 12], 100, 32), [0, 0, 1, 1]);
        assert_eq!(at_ticks(&[1], 100, 32), [0]);
        assert_eq!(at_ticks(&[0, 0], 100, 32), [0]);
        assert_eq!(at_ticks(&[u32::MAX; 4], 100, 32).len(), 32);
    }
}
