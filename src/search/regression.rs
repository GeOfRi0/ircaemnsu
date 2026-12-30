use super::*;
use crate::{bitboard, nnue};

fn fen(s: &str) -> Board {
    bitboard::init();
    nnue::init();
    Board::from_fen(s).unwrap()
}

fn moves(b: &Board) -> Vec<Move> {
    let mut list = MoveList::new();
    generate_moves(b, &mut list);
    list.as_slice().to_vec()
}

fn find(b: &Board, id: &str) -> Move {
    moves(b).into_iter().find(|m| m.to_uci() == id)
        .unwrap_or_else(|| panic!("{} {}", b.to_fen(), id))
}

fn play(b: &mut Board, s: &str) {
    for id in s.split_whitespace() {
        let mv = find(b, id);
        b.make_move(mv);
        assert_eq!(b.hash, b.compute_hash(), "{id}");
    }
}

fn score(s: &mut Searcher, b: &mut Board, d: u8, alpha: i32, beta: i32) -> i32 {
    let stop = AtomicBool::new(false);
    let w = &mut s.workers[0];
    w.iter_depth = d.max(1);
    let before = (b.to_fen(), b.hash);
    let v = w.negamax(b, &s.tt, &[AlignedAtomicU64::new(0)], d, alpha, beta,
                      1, true, false, &stop, &stop);
    assert_eq!(before, (b.to_fen(), b.hash));
    v
}

#[test]
fn stalemate_before_stand_pat_and_pruning() {
    for f in ["7k/5K2/6Q1/8/8/8/8/8 b - - 0 1", "7K/7P/8/3k4/8/8/8/6r1 w - - 1 90"] {
        let mut b = fen(f);
        assert!(!b.in_check() && moves(&b).is_empty());
        let mut s = Searcher::new(1);
        for (a, z) in [(-INF, INF), (-15001, -15000), (-1, 0), (0, 1)] {
            for d in [0, 1, 4] {
                assert_eq!(score(&mut s, &mut b, d, a, z), 0, "{d} {a} {z}");
            }
        }
    }
}

#[test]
fn quiet_move_is_not_stalemate() {
    let mut b = fen("7k/5K2/8/8/6Q1/8/8/8 b - - 0 1");
    assert_eq!(moves(&b).len(), 1);
    assert!(!b.in_check());
    assert_ne!(score(&mut Searcher::new(1), &mut b, 0, -INF, INF), 0);
}

fn at_clock(n: u16) -> Board {
    fen(&format!("4k3/8/8/8/8/8/8/3QK3 w - - {n} 1"))
}

#[test]
fn rule50_cold_cutoffs() {
    for (clock, depth) in [(99, 1), (99, 0), (98, 2), (100, 1)] {
        for (a, z) in [(0, 1), (-INF, INF)] {
            let mut b = at_clock(clock);
            assert_eq!(score(&mut Searcher::new(1), &mut b, depth, a, z), 0, "{clock} {depth}");
        }
    }
}

#[test]
fn rule50_warm_table_both_directions() {
    let mut b = at_clock(0);
    let mut near = at_clock(99);
    assert_eq!(b.hash, near.hash);
    let mut s = Searcher::new(1);
    assert!(score(&mut s, &mut b, 1, -INF, INF) > 0);
    assert_eq!(score(&mut s, &mut near, 1, 0, 1), 0);
    let mut s = Searcher::new(1);
    assert_eq!(score(&mut s, &mut near, 1, -INF, INF), 0);
    assert!(score(&mut s, &mut b, 1, 0, 1) > 0);
}

#[test]
fn rule50_mate_and_resets() {
    let mut mate = fen("7k/6Q1/5K2/8/8/8/8/8 b - - 100 1");
    assert_eq!(score(&mut Searcher::new(1), &mut mate, 1, -INF, INF), -MATE_SCORE + 1);
    for depth in [0, 1] {
        let mut b = fen("7k/8/5KQ1/8/8/8/8/8 w - - 99 1");
        assert!(score(&mut Searcher::new(1), &mut b, depth, -INF, INF) >= MATE_THRESHOLD);
        for f in ["4k3/8/8/8/8/8/P7/3QK3 w - - 99 1", "4k3/8/8/8/8/8/3r4/3QK3 w - - 99 1"] {
            let mut b = fen(f);
            assert!(score(&mut Searcher::new(1), &mut b, depth, -INF, INF) > 0);
        }
    }
}

#[test]
fn ep_hash_and_unmake() {
    for (f, valid) in [
        ("4k3/8/8/3p4/8/8/8/4K3 w - d6 0 1", false),
        ("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1", true),
        ("k3r3/8/8/3pP3/8/8/8/4K3 w - d6 0 1", false),
        ("k3r3/8/8/2PpP3/8/8/8/4K3 w - d6 0 1", true),
        ("k7/8/8/r2pP2K/8/8/8/8 w - d6 0 1", false),
        ("4k3/8/8/8/3Pp3/8/8/4K3 b - d3 0 1", true),
        ("4k3/8/8/8/3Pp3/8/8/4R1K1 b - d3 0 1", false),
    ] {
        let mut b = fen(f);
        let other = fen(&f.replace("d6", "-").replace("d3", "-"));
        assert_eq!(b.hash != other.hash, valid, "{f}");
        assert_eq!(b.to_fen(), f);
        let h = b.hash;
        b.make_null_move();
        assert_eq!(b.hash, b.compute_hash());
        b.unmake_null_move();
        assert_eq!(b.hash, h);
        for mv in moves(&b) {
            b.make_move(mv);
            assert_eq!(b.hash, b.compute_hash());
            b.unmake_move(mv);
            assert_eq!((b.hash, b.to_fen()), (h, f.to_string()));
        }
    }
}

#[test]
fn ep_third_occurrence() {
    let mut b = fen(crate::board::STARTPOS_FEN);
    play(&mut b, "e2e4 g8f6 g1f3 f6g8 f3g1 g8f6 g1f3 f6g8 f3g1");
    let mut s = Searcher::new(1);
    s.workers[0].root_history_ply = 8;
    assert!(s.workers[0].is_repetition(&b));
}

#[test]
fn see_filters_pins() {
    for (f, expected) in [
        ("4k3/8/4p3/3p4/8/8/8/3QR1K1 w - - 0 1", true),
        ("4k3/8/4p3/3p4/8/8/8/3Q2K1 w - - 0 1", false),
        ("4k3/8/2p1p3/3p4/8/8/8/3QR1K1 w - - 0 1", false),
    ] {
        let b = fen(f);
        assert_eq!(see_ge(&b, find(&b, "d1d5"), 0), expected);
    }
}

#[test]
fn promotion_node_shares() {
    for f in ["7k/P7/8/8/8/8/8/K7 w - - 0 1", "1r5k/P7/8/8/8/8/8/K7 w - - 0 1"] {
        let b = fen(f);
        let mut keys = moves(&b)
            .into_iter()
            .map(SearchWorker::root_move_index)
            .collect::<Vec<_>>();
        let n = keys.len();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(n, keys.len());
    }
}

#[test]
fn shared_node_limit() {
    let mut b = fen(crate::board::STARTPOS_FEN);
    let mut s = Searcher::new(4);
    for threads in [4, 2, 1] {
        s.set_threads(threads);
        for cap in [50000, 1, 7, 257, 3000] {
            let (best, _) = s.search_fixed_nodes(&mut b, cap);
            assert!(moves(&b).contains(&best));
            assert_eq!(s.nodes, cap, "threads={threads}");
            assert_eq!(s.nodes, s.workers[..threads].iter().map(|w| w.nodes).sum::<u64>());
        }
    }
}

#[test]
fn long_history_unwinds() {
    let mut b = fen(crate::board::STARTPOS_FEN);
    let mut stack = Vec::new();
    for _ in 0..260 {
        for id in ["g1f3", "g8f6", "f3g1", "f6g8"] {
            let mv = find(&b, id);
            b.make_move(mv);
            stack.push(mv);
        }
    }
    b.make_null_move();
    b.unmake_null_move();
    for mv in stack.into_iter().rev() {
        b.unmake_move(mv);
    }
    assert_eq!(b.to_fen(), crate::board::STARTPOS_FEN);
}

#[test]
fn null_move_keeps_clock_but_cannot_claim_a_repetition() {
    let mut b = at_clock(92);
    let original = b.to_fen();
    b.make_null_move();
    b.make_null_move();
    assert_eq!(b.halfmove_clock, 92);
    let mut s = Searcher::new(1);
    s.workers[0].null_boundary = b.history_ply;
    assert!(!s.workers[0].is_repetition(&b));
    b.unmake_null_move();
    b.unmake_null_move();
    assert_eq!(b.to_fen(), original);
}

#[test]
fn rule50_root_and_mate_priority() {
    let mut s = Searcher::new(1);
    let mut b = at_clock(100);
    let (best, value) = s.search_fixed_nodes(&mut b, 100);
    assert!(moves(&b).contains(&best));
    assert_eq!(value, 0);
    let mut mate = fen("7k/6Q1/5K2/8/8/8/8/8 b - - 100 1");
    assert_eq!(s.search_fixed_nodes(&mut mate, 100), (Move::NULL, -MATE_SCORE));
}

#[test]
fn pinned_piece_can_recapture_on_pin_line() {
    // e6 rook may take e5 while continuing to shield the king on e8.
    let b = fen("4k3/8/4r3/4p3/8/8/8/Q3R1K1 w - - 0 1");
    assert!(!see_ge(&b, find(&b, "a1e5"), 0));
}

#[test]
fn only_legal_ep_is_distinct_after_double_push() {
    for (f, legal) in [
        ("4k3/3p4/8/4P3/8/8/8/4K3 b - - 0 1", true),
        ("k3r3/3p4/8/4P3/8/8/8/4K3 b - - 0 1", false),
    ] {
        let mut b = fen(f);
        let mv = find(&b, "d7d5");
        b.make_move(mv);
        let without = fen(&b.to_fen().replace("d6", "-"));
        assert_eq!(b.hash != without.hash, legal);
        assert_eq!(b.hash, b.compute_hash());
        b.unmake_move(mv);
        assert_eq!(b.to_fen(), f);
    }
}

#[test]
fn clock_sharing_never_crosses_the_draw_horizon() {
    let mut s = Searcher::new(1);
    let w = &mut s.workers[0];
    let fresh = at_clock(0);
    let common = at_clock(16);
    w.iter_depth = 10;
    assert_eq!(w.tt_key(&fresh, 10, 0), w.tt_key(&common, 10, 0));
    let near = [17, 50, 80, 95, 96, 97, 98, 99, 100];
    let mut keys = std::collections::HashSet::new();
    keys.insert(w.tt_key(&fresh, 10, 0));
    for clock in near {
        assert!(keys.insert(w.tt_key(&at_clock(clock), 10, 0)));
    }
    w.iter_depth = 20;
    assert_ne!(w.tt_key(&fresh, 20, 0), w.tt_key(&common, 20, 0));
    assert_ne!(w.tt_key(&fresh, 20, 0), fresh.hash);
}
