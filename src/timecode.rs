pub fn parse(s: &str) -> Result<u64, String> {
    let bad = "Укажите время в формате HH:MM:SS";
    if s.len() != 8
        || !s
            .split(':')
            .all(|p| p.len() == 2 && p.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err(bad.into());
    }
    let h = s[0..2].parse::<u64>().unwrap();
    let m = s[3..5].parse::<u64>().unwrap();
    let t = s[6..].parse::<u64>().unwrap();
    if m >= 60 || t >= 60 {
        return Err(bad.into());
    }
    Ok(h * 3600 + m * 60 + t)
}
pub fn range(a: &str, b: &str, d: Option<f64>) -> Result<u64, String> {
    let (x, y) = (parse(a)?, parse(b)?);
    if x >= y || d.is_some_and(|v| y as f64 > v) {
        return Err("Проверьте конец фрагмента и длительность ролика".into());
    }
    Ok(y - x)
}
pub fn show(t: u64) -> String {
    format!("{:02}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60)
}
#[test]
fn times() {
    assert_eq!(parse("01:02:03"), Ok(3723));
    for s in ["00:60:00", "00:00:60", "0:00:00", "-1:00:00"] {
        assert!(parse(s).is_err())
    }
}
#[test]
fn bounds() {
    let a = "00:00:10";
    let b = "00:00:20";
    assert_eq!(range(a, b, Some(20.)), Ok(10));
    assert!(range(a, b, Some(19.)).is_err());
    assert!(range(b, a, None).is_err());
    assert!(range(a, a, None).is_err())
}
