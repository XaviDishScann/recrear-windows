//! Array.prototype.sort de V8 paso a paso. Desde V8 15.3 (Chrome 153) es PowerSort: tramos mínimos repartidos como minrun_next()
//! de CPython y fusión por «potencias» de nodo; la fusión y el galope (MergeAt, GallopLeft/Right, MergeLow/High) son los de TimSort.
//! Con un comparador coherente ambos dan el mismo orden; con NaN o no transitivo, no: por eso se emula el de Chrome 153.
//! sort_by_timsort conserva el de V8 ≤ 14 (node 22) para comparar.
//! Da el mismo orden que V8 incluso con comparadores incoherentes (NaN, no transitivos).
//! El comparador devuelve un f64 como en JS: solo cuenta si es < 0 (NaN cuenta como «no menor»).

const MIN_GALLOP_WINS: usize = 7;

pub fn sort_by_timsort<T: Clone, F: FnMut(&T, &T) -> f64>(v: &mut Vec<T>, mut cmp: F) {
    let n = v.len();
    if n < 2 { return; }
    let mut st = State { runs: Vec::new(), min_gallop: 7 };
    let mut remaining = n; let mut low = 0usize;
    let min_run = compute_min_run(remaining);
    while remaining != 0 {
        let mut cur = count_and_make_run(v, low, low + remaining, &mut cmp);
        if cur < min_run {
            let forced = min_run.min(remaining);
            binary_insertion_sort(v, low, low + cur, low + forced, &mut cmp);
            cur = forced;
        }
        st.runs.push((low, cur));
        merge_collapse(v, &mut st, &mut cmp);
        low += cur; remaining -= cur;
    }
    merge_force_collapse(v, &mut st, &mut cmp);
}

/// NodePower de array-sort.tq (camino de 64 bits)
fn node_power(s1: usize, n1: usize, n2: usize, n: usize) -> u32 {
    let a = 2 * s1 as i64 + n1 as i64; let b = a + n1 as i64 + n2 as i64; let nn = n as i64;
    let a32 = ((a << 30) / nn) as i32 as u32; let b32 = ((b << 30) / nn) as i32 as u32;
    (a32 ^ b32).leading_zeros()
}

pub fn sort_by<T: Clone, F: FnMut(&T, &T) -> f64>(v: &mut Vec<T>, mut cmp: F) {
    let length = v.len();
    if length < 2 { return; }
    // ArrayPowerSortTail: con menos de JSArray::kMaxInlineSortLength (16) elementos, inserción binaria directa
    if length < 16 { binary_insertion_sort(v, 0, 0, length, &mut cmp); return; }
    let mut st = State { runs: Vec::new(), min_gallop: 7 };
    let mut powers: Vec<u32> = Vec::new();
    let (mut mr_step, mut mr_mask) = (length, 0usize);
    while mr_step >= 64 { mr_step >>= 1; mr_mask = (mr_mask << 1) | 1; }
    let mr_rem = length & mr_mask; let mr_thr = mr_mask + 1; let mut mr_acc = 0usize;
    let mut remaining = length; let mut low = 0usize;
    while remaining != 0 {
        mr_acc += mr_rem; let mut min_run = mr_step;
        if mr_acc >= mr_thr { mr_acc -= mr_thr; min_run += 1; }
        let mut cur = count_and_make_run(v, low, low + remaining, &mut cmp);
        if cur < min_run { let forced = min_run.min(remaining); binary_insertion_sort(v, low, low + cur, low + forced, &mut cmp); cur = forced; }
        if st.runs.is_empty() {
            if cur == remaining { return; }
            st.runs.push((low, cur)); powers.push(0);
        } else {
            let (pb, pl) = *st.runs.last().unwrap();
            let p = node_power(pb, pl, cur, length);
            while st.runs.len() > 1 && powers[st.runs.len() - 2] > p { let i = st.runs.len() - 2; merge_at(v, &mut st, i, &mut cmp); }
            let k = st.runs.len() - 1; if powers.len() <= k { powers.resize(k + 1, 0); } powers[k] = p;
            st.runs.push((low, cur));
        }
        low += cur; remaining -= cur;
    }
    merge_force_collapse(v, &mut st, &mut cmp);
}

struct State { runs: Vec<(usize, usize)>, min_gallop: usize }

#[inline] fn lt(o: f64) -> bool { o < 0.0 }

fn compute_min_run(mut n: usize) -> usize { let mut r = 0; while n >= 64 { r |= n & 1; n >>= 1; } n + r }

fn binary_insertion_sort<T: Clone, F: FnMut(&T, &T) -> f64>(a: &mut [T], low: usize, start_arg: usize, high: usize, cmp: &mut F) {
    let mut start = if low == start_arg { start_arg + 1 } else { start_arg };
    while start < high {
        let (mut left, mut right) = (low, start);
        let pivot = a[start].clone();
        while left < right {
            let mid = left + ((right - left) >> 1);
            if lt(cmp(&pivot, &a[mid])) { right = mid; } else { left = mid + 1; }
        }
        let mut p = start; while p > left { a[p] = a[p - 1].clone(); p -= 1; }
        a[left] = pivot;
        start += 1;
    }
}

fn count_and_make_run<T: Clone, F: FnMut(&T, &T) -> f64>(a: &mut [T], low_arg: usize, high: usize, cmp: &mut F) -> usize {
    let low = low_arg + 1;
    if low == high { return 1; }
    let mut run = 2;
    let desc = lt(cmp(&a[low], &a[low - 1]));
    let mut prev = low;
    let mut idx = low + 1;
    while idx < high {
        let o = cmp(&a[idx], &a[prev]);
        if desc { if !lt(o) { break; } } else if lt(o) { break; }
        prev = idx; run += 1; idx += 1;
    }
    if desc { a[low_arg..low_arg + run].reverse(); }
    run
}

fn inv(runs: &[(usize, usize)], n: isize) -> bool {
    if n < 2 { return true; }
    let n = n as usize;
    runs[n - 2].1 > runs[n - 1].1 + runs[n].1
}

fn merge_collapse<T: Clone, F: FnMut(&T, &T) -> f64>(a: &mut [T], st: &mut State, cmp: &mut F) {
    while st.runs.len() > 1 {
        let mut n = st.runs.len() as isize - 2;
        if !inv(&st.runs, n + 1) || !inv(&st.runs, n) {
            if st.runs[(n - 1) as usize].1 < st.runs[(n + 1) as usize].1 { n -= 1; }
            merge_at(a, st, n as usize, cmp);
        } else if st.runs[n as usize].1 <= st.runs[(n + 1) as usize].1 {
            merge_at(a, st, n as usize, cmp);
        } else { break; }
    }
}

fn merge_force_collapse<T: Clone, F: FnMut(&T, &T) -> f64>(a: &mut [T], st: &mut State, cmp: &mut F) {
    while st.runs.len() > 1 {
        let mut n = st.runs.len() - 2;
        if n > 0 && st.runs[n - 1].1 < st.runs[n + 1].1 { n -= 1; }
        merge_at(a, st, n, cmp);
    }
}

fn merge_at<T: Clone, F: FnMut(&T, &T) -> f64>(a: &mut [T], st: &mut State, i: usize, cmp: &mut F) {
    let (mut base_a, mut len_a) = st.runs[i];
    let (base_b, mut len_b) = st.runs[i + 1];
    st.runs[i].1 = len_a + len_b;
    st.runs.remove(i + 1);
    let key_right = a[base_b].clone();
    let k = gallop_right(a, &key_right, base_a, len_a, 0, cmp);
    base_a += k; len_a -= k;
    if len_a == 0 { return; }
    let key_left = a[base_a + len_a - 1].clone();
    len_b = gallop_left(a, &key_left, base_b, len_b, len_b - 1, cmp);
    if len_b == 0 { return; }
    if len_a <= len_b { merge_low(a, st, base_a, len_a, base_b, len_b, cmp); } else { merge_high(a, st, base_a, len_a, base_b, len_b, cmp); }
}

fn gallop_left<T, F: FnMut(&T, &T) -> f64>(arr: &[T], key: &T, base: usize, length: usize, hint: usize, cmp: &mut F) -> usize {
    let mut last_ofs: isize = 0; let mut offset: isize = 1;
    let hint_i = hint as isize; let length_i = length as isize;
    if lt(cmp(&arr[base + hint], key)) {
        let max_ofs = length_i - hint_i;
        while offset < max_ofs {
            if !lt(cmp(&arr[(base as isize + hint_i + offset) as usize], key)) { break; }
            last_ofs = offset; offset = (offset << 1) + 1;
            if offset <= 0 { offset = max_ofs; }
        }
        if offset > max_ofs { offset = max_ofs; }
        last_ofs += hint_i; offset += hint_i;
    } else {
        let max_ofs = hint_i + 1;
        while offset < max_ofs {
            if lt(cmp(&arr[(base as isize + hint_i - offset) as usize], key)) { break; }
            last_ofs = offset; offset = (offset << 1) + 1;
            if offset <= 0 { offset = max_ofs; }
        }
        if offset > max_ofs { offset = max_ofs; }
        let tmp = last_ofs; last_ofs = hint_i - offset; offset = hint_i - tmp;
    }
    last_ofs += 1;
    while last_ofs < offset {
        let m = last_ofs + ((offset - last_ofs) >> 1);
        if lt(cmp(&arr[(base as isize + m) as usize], key)) { last_ofs = m + 1; } else { offset = m; }
    }
    offset as usize
}

fn gallop_right<T, F: FnMut(&T, &T) -> f64>(arr: &[T], key: &T, base: usize, length: usize, hint: usize, cmp: &mut F) -> usize {
    let mut last_ofs: isize = 0; let mut offset: isize = 1;
    let hint_i = hint as isize; let length_i = length as isize;
    if lt(cmp(key, &arr[base + hint])) {
        let max_ofs = hint_i + 1;
        while offset < max_ofs {
            if !lt(cmp(key, &arr[(base as isize + hint_i - offset) as usize])) { break; }
            last_ofs = offset; offset = (offset << 1) + 1;
            if offset <= 0 { offset = max_ofs; }
        }
        if offset > max_ofs { offset = max_ofs; }
        let tmp = last_ofs; last_ofs = hint_i - offset; offset = hint_i - tmp;
    } else {
        let max_ofs = length_i - hint_i;
        while offset < max_ofs {
            if lt(cmp(key, &arr[(base as isize + hint_i + offset) as usize])) { break; }
            last_ofs = offset; offset = (offset << 1) + 1;
            if offset <= 0 { offset = max_ofs; }
        }
        if offset > max_ofs { offset = max_ofs; }
        last_ofs += hint_i; offset += hint_i;
    }
    last_ofs += 1;
    while last_ofs < offset {
        let m = last_ofs + ((offset - last_ofs) >> 1);
        if lt(cmp(key, &arr[(base as isize + m) as usize])) { offset = m; } else { last_ofs = m + 1; }
    }
    offset as usize
}

fn merge_low<T: Clone, F: FnMut(&T, &T) -> f64>(a: &mut [T], st: &mut State, base_a: usize, mut len_a: usize, base_b: usize, mut len_b: usize, cmp: &mut F) {
    let tmp: Vec<T> = a[base_a..base_a + len_a].to_vec();
    let mut dest = base_a; let mut ct = 0usize; let mut cb = base_b;
    a[dest] = a[cb].clone(); dest += 1; cb += 1;
    // 0 = Succeed, 1 = CopyB
    let outcome: u8 = 'outer: {
        len_b -= 1; if len_b == 0 { break 'outer 0; }
        if len_a == 1 { break 'outer 1; }
        let mut min_gallop = st.min_gallop;
        loop {
            let mut wins_a = 0usize; let mut wins_b = 0usize;
            loop {
                if lt(cmp(&a[cb], &tmp[ct])) {
                    a[dest] = a[cb].clone(); dest += 1; cb += 1;
                    wins_b += 1; len_b -= 1; wins_a = 0;
                    if len_b == 0 { break 'outer 0; }
                    if wins_b >= min_gallop { break; }
                } else {
                    a[dest] = tmp[ct].clone(); dest += 1; ct += 1;
                    wins_a += 1; len_a -= 1; wins_b = 0;
                    if len_a == 1 { break 'outer 1; }
                    if wins_a >= min_gallop { break; }
                }
            }
            min_gallop += 1;
            let mut first = true;
            while wins_a >= MIN_GALLOP_WINS || wins_b >= MIN_GALLOP_WINS || first {
                first = false;
                min_gallop = if min_gallop > 1 { min_gallop - 1 } else { 1 };
                st.min_gallop = min_gallop;
                let key = a[cb].clone();
                wins_a = gallop_right(&tmp, &key, ct, len_a, 0, cmp);
                if wins_a > 0 {
                    for j in 0..wins_a { a[dest + j] = tmp[ct + j].clone(); }
                    dest += wins_a; ct += wins_a; len_a -= wins_a;
                    if len_a == 1 { break 'outer 1; }
                    if len_a == 0 { break 'outer 0; }
                }
                a[dest] = a[cb].clone(); dest += 1; cb += 1;
                len_b -= 1; if len_b == 0 { break 'outer 0; }
                let key = tmp[ct].clone();
                wins_b = gallop_left(a, &key, cb, len_b, 0, cmp);
                if wins_b > 0 {
                    for j in 0..wins_b { a[dest + j] = a[cb + j].clone(); }
                    dest += wins_b; cb += wins_b; len_b -= wins_b;
                    if len_b == 0 { break 'outer 0; }
                }
                a[dest] = tmp[ct].clone(); dest += 1; ct += 1;
                len_a -= 1; if len_a == 1 { break 'outer 1; }
            }
            min_gallop += 1; st.min_gallop = min_gallop;
        }
    };
    if outcome == 0 {
        for j in 0..len_a { a[dest + j] = tmp[ct + j].clone(); }
    } else {
        for j in 0..len_b { a[dest + j] = a[cb + j].clone(); }
        a[dest + len_b] = tmp[ct].clone();
    }
}

fn merge_high<T: Clone, F: FnMut(&T, &T) -> f64>(a: &mut [T], st: &mut State, base_a: usize, mut len_a: usize, base_b: usize, mut len_b: usize, cmp: &mut F) {
    let tmp: Vec<T> = a[base_b..base_b + len_b].to_vec();
    let mut dest: isize = (base_b + len_b - 1) as isize; let mut ct: isize = len_b as isize - 1; let mut ca: isize = (base_a + len_a - 1) as isize;
    a[dest as usize] = a[ca as usize].clone(); dest -= 1; ca -= 1;
    // 0 = Succeed, 1 = CopyA
    let outcome: u8 = 'outer: {
        len_a -= 1; if len_a == 0 { break 'outer 0; }
        if len_b == 1 { break 'outer 1; }
        let mut min_gallop = st.min_gallop;
        loop {
            let mut wins_a = 0usize; let mut wins_b = 0usize;
            loop {
                if lt(cmp(&tmp[ct as usize], &a[ca as usize])) {
                    a[dest as usize] = a[ca as usize].clone(); dest -= 1; ca -= 1;
                    wins_a += 1; len_a -= 1; wins_b = 0;
                    if len_a == 0 { break 'outer 0; }
                    if wins_a >= min_gallop { break; }
                } else {
                    a[dest as usize] = tmp[ct as usize].clone(); dest -= 1; ct -= 1;
                    wins_b += 1; len_b -= 1; wins_a = 0;
                    if len_b == 1 { break 'outer 1; }
                    if wins_b >= min_gallop { break; }
                }
            }
            min_gallop += 1;
            let mut first = true;
            while wins_a >= MIN_GALLOP_WINS || wins_b >= MIN_GALLOP_WINS || first {
                first = false;
                min_gallop = if min_gallop > 1 { min_gallop - 1 } else { 1 };
                st.min_gallop = min_gallop;
                let key = tmp[ct as usize].clone();
                let k = gallop_right(a, &key, base_a, len_a, len_a - 1, cmp);
                wins_a = len_a - k;
                if wins_a > 0 {
                    dest -= wins_a as isize; ca -= wins_a as isize;
                    for j in (0..wins_a).rev() { a[(dest + 1) as usize + j] = a[(ca + 1) as usize + j].clone(); }
                    len_a -= wins_a;
                    if len_a == 0 { break 'outer 0; }
                }
                a[dest as usize] = tmp[ct as usize].clone(); dest -= 1; ct -= 1;
                len_b -= 1; if len_b == 1 { break 'outer 1; }
                let key = a[ca as usize].clone();
                let k = gallop_left(&tmp, &key, 0, len_b, len_b - 1, cmp);
                wins_b = len_b - k;
                if wins_b > 0 {
                    dest -= wins_b as isize; ct -= wins_b as isize;
                    for j in 0..wins_b { a[(dest + 1) as usize + j] = tmp[(ct + 1) as usize + j].clone(); }
                    len_b -= wins_b;
                    if len_b == 1 { break 'outer 1; }
                    if len_b == 0 { break 'outer 0; }
                }
                a[dest as usize] = a[ca as usize].clone(); dest -= 1; ca -= 1;
                len_a -= 1; if len_a == 0 { break 'outer 0; }
            }
            min_gallop += 1; st.min_gallop = min_gallop;
        }
    };
    if outcome == 0 {
        if len_b > 0 { let d0 = (dest - (len_b as isize - 1)) as usize; for j in 0..len_b { a[d0 + j] = tmp[j].clone(); } }
    } else {
        dest -= len_a as isize; ca -= len_a as isize;
        for j in (0..len_a).rev() { a[(dest + 1) as usize + j] = a[(ca + 1) as usize + j].clone(); }
        a[dest as usize] = tmp[ct as usize].clone();
    }
}
