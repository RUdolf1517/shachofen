"""Compare complete sorted legal lists and draw predicates after every ply."""
import argparse
import random
import subprocess
from oracle import FIX, get_pgn_games, chess

parser = argparse.ArgumentParser()
parser.add_argument("binary")
parser.add_argument("--games", type=int, default=10000)
args = parser.parse_args()
rng = random.Random(217)
games = []
expected = []


def position(board):
    moves = sorted(board.legal_moves, key=lambda m: m.uci())
    terminal = len(moves) <= 1 or board.is_insufficient_material() or board.can_claim_draw()
    expected.append(" ".join([str(int(terminal)), *(m.uci() for m in moves)]))
    return [] if terminal else moves


def check():
    result = subprocess.run([args.binary], text=True, capture_output=True,
                            input="\n".join(games) + "\n", check=True)
    for i, (actual, wanted) in enumerate(zip(result.stdout.splitlines(), expected, strict=True)):
        if actual != wanted:
            raise ValueError(f"position {i}: {actual} != {wanted}")
    games.clear()
    expected.clear()


# Reach every position from the standard start so that the Rust adapter
# also checks the legal alphabet immediately before each special move.
lines = {
    "mate": "f3 e5 g4 Qh4#",
    "stalemate": "e3 a5 Qh5 Ra6 Qxa5 h5 Qxc7 Rah6 h4 f6 Qxd7+ Kf7 Qxb7 Qd3 Qxb8 Qh7 Qxc8 Kg6 Qe6",
    "en passant": "e4 a6 e5 d5 exd6",
    "both castles": "e4 e5 Nf3 Nc6 Bb5 d6 O-O Bd7 d4 Qe7 Nc3 O-O-O",
}
for piece in "BNQR":
    lines[piece] = f"a4 h5 a5 h4 a6 h3 axb7 hxg2 bxa8={piece}"
for label, line in lines.items():
    board = chess.Board()
    position(board)
    for san in line.split():
        board.push_san(san)
        position(board)
    if label == "mate" and not board.is_checkmate():
        raise ValueError("Checkmate line changed")
    if label == "stalemate" and not board.is_stalemate():
        raise ValueError("Stalemate line changed")
    games.append(" ".join(m.uci() for m in board.move_stack))
check()

for name in ("castling-promotion", "fifty-move", "insufficient", "threefold"):
    board = chess.Board()
    position(board)
    for move in get_pgn_games((FIX / f"pgn/{name}.pgn").read_text())[0].mainline_moves():
        board.push(move)
        position(board)
    games.append(" ".join(m.uci() for m in board.move_stack))
check()
for game in range(args.games):
    board = chess.Board()
    moves = position(board)
    for _ in range(rng.randint(1, 60)):
        if not moves:
            break
        board.push(rng.choice(moves))
        moves = position(board)
    games.append(" ".join(m.uci() for m in board.move_stack))
    if len(games) == 100:
        check()
if games:
    check()
print(args.games, "random games OK")
