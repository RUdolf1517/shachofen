"""Generate one independent v2 segment fixture using python-chess."""
from bisect import bisect_right
from itertools import chain, repeat

import chess


def encode(data):
    src = chain(data, repeat(0x55))
    code = bytes(next(src) for _ in range(8))
    low, high = bytes(8), b"\xff" * 8
    remaining, delayed, game = len(data), 0, 0
    while remaining:
        board = chess.Board()
        print(f'[Shachofen "2"]\n[Segment "7"]\n[Seq "{game}"]\n[Result "*"]\n')
        while remaining:
            moves = sorted(board.legal_moves, key=lambda m: m.uci())
            if len(moves) <= 1 or board.is_insufficient_material() or board.can_claim_draw():
                break
            left = int.from_bytes(low, "big")
            width = int.from_bytes(high, "big") + 1 - left
            cuts = [left + width*i//len(moves) for i in range(len(moves)+1)]
            i = bisect_right(cuts, int.from_bytes(code, "big"))-1
            low = cuts[i].to_bytes(8, "big")
            high = (cuts[i+1]-1).to_bytes(8, "big")
            move = moves[i]
            if board.turn:
                print(f"{board.fullmove_number}.", end=" ")
            print(board.san(move), end="\n" if board.ply() % 10 == 9 else " ")
            board.push(move)
            while remaining:
                if low[0] == high[0]:
                    remaining -= delayed + 1
                    delayed = 0
                    drop = 0
                elif int.from_bytes(high, "big") - int.from_bytes(low, "big") < 2**48:
                    assert low[1] == 255 and high[1] == 0
                    delayed += 1
                    drop = 1
                else:
                    break
                low = low[:drop]+low[drop+1:]+b"\x00"
                high = high[:drop]+high[drop+1:]+b"\xff"
                code = code[:drop]+code[drop+1:]+bytes([next(src)])
        print("*\n" if remaining else "*")
        game += 1


if __name__ == "__main__":
    encode(b"\x01" + bytes(15) + bytes(range(128)))
