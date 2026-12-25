use super::util::data;
use std::collections::BTreeMap;
use std::path::Path;

type Found = BTreeMap<String, (u64, Option<String>)>;

fn varint(b: &[u8], i: &mut usize) -> Option<usize> {
    let (mut out, mut shift) = (0u64, 0);
    loop {
        let c = *b.get(*i)?;
        *i += 1;
        out |= ((c & 127) as u64) << shift;
        if c < 128 {
            return usize::try_from(out).ok();
        }
        shift += 7;
        if shift > 63 {
            return None;
        }
    }
}

fn take<'a>(b: &'a [u8], i: &mut usize, n: usize) -> Option<&'a [u8]> {
    let end = i.checked_add(n)?;
    let s = b.get(*i..end)?;
    *i = end;
    Some(s)
}

fn number(b: &[u8]) -> usize {
    b.iter().rev().fold(0, |n, x| (n << 8) | *x as usize)
}

fn unsnap(b: &[u8]) -> Option<Vec<u8>> {
    let mut i = 0;
    let n = varint(b, &mut i)?;
    if n > 32 << 20 {
        return None;
    }
    let mut out: Vec<u8> = Vec::with_capacity(n);
    while i < b.len() {
        let t = b[i] as usize;
        i += 1;
        let (len, back) = match t & 3 {
            0 => {
                let mut len = t >> 2;
                if len >= 60 {
                    len = number(take(b, &mut i, len - 59)?);
                }
                out.extend_from_slice(take(b, &mut i, len.checked_add(1)?)?);
                continue;
            }
            1 => (((t >> 2) & 7) + 4, ((t >> 5) << 8) | number(take(b, &mut i, 1)?)),
            2 => ((t >> 2) + 1, number(take(b, &mut i, 2)?)),
            _ => ((t >> 2) + 1, number(take(b, &mut i, 4)?)),
        };
        if back == 0 || back > out.len() || out.len() + len > n {
            return None;
        }
        for _ in 0..len {
            out.push(out[out.len() - back]);
        }
    }
    (out.len() == n).then_some(out)
}

fn block(d: &[u8], at: usize, n: usize) -> Option<Vec<u8>> {
    let end = at.checked_add(n)?;
    let b = d.get(at..end)?;
    match d.get(end)? {
        0 => Some(b.to_vec()),
        1 => unsnap(b),
        _ => None,
    }
}

fn entries(b: &[u8]) -> Vec<(Vec<u8>, Vec<u8>)> {
    let mut out = Vec::new();
    let Some(tail) = b.len().checked_sub(4) else { return out };
    let Some(end) = number(&b[tail..]).checked_mul(4).and_then(|n| tail.checked_sub(n)) else { return out };
    let (mut i, mut key) = (0, Vec::new());
    while i < end {
        let Some((same, more, len)) = varint(b, &mut i).and_then(|s| Some((s, varint(b, &mut i)?, varint(b, &mut i)?))) else { break };
        if same > key.len() {
            break;
        }
        key.truncate(same);
        let Some(k) = take(b, &mut i, more) else { break };
        key.extend_from_slice(k);
        let Some(v) = take(b, &mut i, len) else { break };
        out.push((key.clone(), v.to_vec()));
    }
    out
}

fn note(found: &mut Found, seq: u64, key: &[u8], val: Option<&[u8]>) {
    let Some(at) = key.windows(4).position(|w| w == b"vmt.") else { return };
    let Ok(name) = std::str::from_utf8(&key[at + 4..]) else { return };
    let text = val.and_then(|v| match v.split_first()? {
        (1, s) => Some(s.iter().map(|c| *c as char).collect()),
        (0, s) => String::from_utf16(&s.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()).ok(),
        _ => None,
    });
    if found.get(name).is_none_or(|x| x.0 <= seq) {
        found.insert(name.into(), (seq, text));
    }
}

fn table(d: &[u8], found: &mut Found) -> Option<()> {
    let mut i = d.len().checked_sub(48)?;
    varint(d, &mut i)?;
    varint(d, &mut i)?;
    let (at, n) = (varint(d, &mut i)?, varint(d, &mut i)?);
    for (_, h) in entries(&block(d, at, n)?) {
        let mut j = 0;
        let Some(b) = varint(&h, &mut j).and_then(|a| block(d, a, varint(&h, &mut j)?)) else { continue };
        for (k, v) in entries(&b) {
            let Some(cut) = k.len().checked_sub(8) else { continue };
            note(found, (number(&k[cut..]) >> 8) as u64, &k[..cut], (k[cut] == 1).then_some(&v[..]));
        }
    }
    Some(())
}

fn batch(b: &[u8], found: &mut Found) -> Option<()> {
    let seq = number(b.get(..8)?) as u64;
    let (count, mut i) = (number(b.get(8..12)?), 12);
    for n in 0..count {
        let kind = *b.get(i)?;
        i += 1;
        let len = varint(b, &mut i)?;
        let k = take(b, &mut i, len)?;
        let v = if kind == 1 {
            let len = varint(b, &mut i)?;
            Some(take(b, &mut i, len)?)
        } else {
            None
        };
        note(found, seq + n as u64, k, v);
    }
    Some(())
}

fn journal(d: &[u8], found: &mut Found) -> Option<()> {
    let (mut p, mut buf) = (0, Vec::new());
    while p + 7 <= d.len() {
        let left = 32768 - p % 32768;
        if left < 7 {
            p += left;
            continue;
        }
        let (n, kind) = (number(&d[p + 4..p + 6]), d[p + 6]);
        p += 7;
        let part = take(d, &mut p, n)?;
        match kind {
            1 | 2 => buf = part.to_vec(),
            3 | 4 => buf.extend_from_slice(part),
            _ => break,
        }
        if matches!(kind, 1 | 4) {
            batch(&buf, found);
        }
    }
    Some(())
}

fn read(dir: &Path) -> Option<(std::time::SystemTime, String)> {
    let mut found = Found::new();
    let mut newest = std::time::UNIX_EPOCH;
    for f in std::fs::read_dir(dir).ok()?.flatten() {
        let path = f.path();
        let kind = path.extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase();
        if kind != "ldb" && kind != "log" {
            continue;
        }
        let Ok(d) = std::fs::read(&path) else { continue };
        if let Ok(t) = f.metadata().and_then(|m| m.modified()) {
            newest = newest.max(t);
        }
        if kind == "ldb" { table(&d, &mut found) } else { journal(&d, &mut found) };
    }
    let text: String = found.into_iter().filter_map(|(k, (_, v))| Some(format!("{k}={}\n", v?))).filter(|l| l.lines().count() == 1).collect();
    (!text.is_empty()).then_some((newest, text))
}

pub fn find() -> Option<String> {
    ["webview2_data", "webview2_data_admin"].iter().filter_map(|n| read(&data(n).join("EBWebView/Default/Local Storage/leveldb"))).max_by_key(|x| x.0).map(|x| x.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(seq: u64, pairs: &[(&str, &[u8])]) -> Vec<u8> {
        let mut b = seq.to_le_bytes().to_vec();
        b.extend((pairs.len() as u32).to_le_bytes());
        for (k, v) in pairs {
            let k = [b"_app://x\0\x01".as_slice(), k.as_bytes()].concat();
            b.extend([1, k.len() as u8]);
            b.extend(k);
            b.push(v.len() as u8);
            b.extend(*v);
        }
        let mut out = vec![0; 4];
        out.extend((b.len() as u16).to_le_bytes());
        out.push(1);
        out.extend(b);
        out
    }

    #[test]
    fn reads_the_newest_choice() {
        let mut d = record(5, &[("vmt.theme", b"\x01slate"), ("vmt.font", b"\x01Inter")]);
        d.extend(record(9, &[("vmt.theme", b"\x01nord"), ("other", b"\x01x")]));
        let mut f = Found::new();
        journal(&d, &mut f);
        assert_eq!(f["theme"].1.as_deref(), Some("nord"));
        assert_eq!((f["font"].1.as_deref(), f.len()), (Some("Inter"), 2));
    }

    #[test]
    fn broken_files_never_crash() {
        assert_eq!(unsnap(&[5, 16, b'h', b'e', b'l', b'l', b'o']).as_deref(), Some(&b"hello"[..]));
        assert_eq!(unsnap(&[6, 0, b'a', 5, 1]).as_deref(), Some(&b"aaaaaa"[..]));
        let good = record(5, &[("vmt.theme", b"\x01slate")]);
        let mut x = 7u32;
        for n in 0..20000usize {
            let mut d = good.clone();
            d.resize(good.len() + n % 90, 0);
            for _ in 0..n % 9 {
                x = x.wrapping_mul(1664525).wrapping_add(1013904223);
                let at = (x >> 8) as usize % d.len();
                d[at] = x as u8;
            }
            let mut f = Found::new();
            journal(&d, &mut f);
            table(&d, &mut f);
            unsnap(&d);
            entries(&d);
        }
    }

    #[test]
    #[ignore]
    fn real_folder() {
        println!("{:?}", read(Path::new(&std::env::var("VELS_OLD").unwrap())));
    }
}
