#!/usr/bin/env python3
# Rewrites the parse tables of tree-sitter-sequel's generated parser.c so
# they take a third of the space (C15), without changing a single parse.
#
#   python3 compact.py <upstream src/parser.c> <out parser.c>
#
# tree-sitter stores a parse state in one of two ways. A "large" state is a
# full row with one entry per grammar symbol (820 for this grammar), most of
# them zero. A "small" state lists only its non-zero entries, grouped by
# value. The generator keeps every state with more than 64 entries as a
# large row: 6,237 of the 32,966 states here, 10 MB of mostly zeros, about
# half of the whole lockpick binary.
#
# This script turns all but the first KEEP_LARGE of those rows into small
# states. The runtime reads both forms (ts_language_lookup in tree-sitter's
# language.h), so every lookup returns the same value as before and every
# tree is the same. A small state is a short linear scan instead of an array
# index; the first states, the busiest ones, stay large so the parse of a
# migration is about 2% slower, not 8%.
#
# Only these three tables change; the lexer, symbols, actions and the
# external scanner are copied as they are.

import re
import sys

KEEP_LARGE = 600


def main(src_path, out_path):
    src = open(src_path, encoding="utf-8").read()

    def define(name):
        return int(re.search(r"#define %s (\d+)" % name, src).group(1))

    large = define("LARGE_STATE_COUNT")
    symbols = define("SYMBOL_COUNT")
    states = define("STATE_COUNT")
    if large <= KEEP_LARGE:
        sys.exit("nothing to do: %d large states" % large)

    # Symbol names as numbers, from `enum ts_symbol_identifiers`.
    values = {"ts_builtin_sym_end": 0}
    enum = src[: src.index("static const char * const ts_symbol_names")]
    for m in re.finditer(r"^  (\w+) = (\d+),$", enum, re.M):
        values[m.group(1)] = int(m.group(2))

    def value(token):
        token = token.strip()
        m = re.fullmatch(r"(?:ACTIONS|STATE)\((\d+)\)", token)
        if m:
            return int(m.group(1))
        if token.isdigit():
            return int(token)
        return values[token]

    def section(head):
        start = src.index(head)
        end = src.index("\n};\n", start) + len("\n};\n")
        return start, end, src[start:end]

    ps, pe, parse_table = section("static const uint16_t ts_parse_table[")
    ss, se, small_table = section("static const uint16_t ts_small_parse_table[]")
    ms, me, small_map = section("static const uint32_t ts_small_parse_table_map[]")
    assert pe <= ss and se <= ms

    # Large rows: `[STATE(n)] = { [symbol] = ACTIONS(k), ... },`
    rows = []
    parts = re.split(r"\n  \[STATE\((\d+)\)\] = \{", parse_table)
    for i in range(1, len(parts), 2):
        assert int(parts[i]) == len(rows)
        row = [0] * symbols
        for m in re.finditer(r"\n    \[(\w+)\] = ([^,]+),", parts[i + 1]):
            row[values[m.group(1)]] = value(m.group(2))
        rows.append(row)
    assert len(rows) == large

    # The existing small table, checking every `[offset] =` against its position.
    small = []
    body = small_table[small_table.index("{") + 1 :]
    for m in re.finditer(r"\[(\d+)\] = |([^,\s\[]+(?:\(\d+\))?),", body):
        if m.group(1) is not None:
            assert int(m.group(1)) == len(small)
        else:
            small.append(value(m.group(2)))
    offsets = [int(x) for x in re.findall(r"\] = (\d+),", small_map[small_map.index("{") + 1 :])]
    assert len(offsets) == states - large

    # Rows KEEP_LARGE.. become small states, in front of the existing ones:
    # [group count] then, per group, [value, symbol count, symbols...].
    moved = []
    moved_offsets = []
    for row in rows[KEEP_LARGE:]:
        groups = {}
        for symbol, v in enumerate(row):
            if v:
                groups.setdefault(v, []).append(symbol)
        moved_offsets.append(len(moved))
        moved.append(len(groups))
        for v, syms in sorted(groups.items(), key=lambda g: (-len(g[1]), g[0])):
            moved += [v, len(syms)] + syms
    new_small = moved + small
    new_offsets = moved_offsets + [o + len(moved) for o in offsets]
    assert max(new_small) <= 0xFFFF

    def numbers(xs, per_line):
        return ",\n".join(",".join(map(str, xs[i : i + per_line])) for i in range(0, len(xs), per_line))

    out = src[:ps]
    out += "static const uint16_t ts_parse_table[LARGE_STATE_COUNT][SYMBOL_COUNT] = {\n"
    out += ",\n".join("{" + numbers(row, 32) + "}" for row in rows[:KEEP_LARGE])
    out += "\n};\n"
    out += src[pe:ss]
    out += "static const uint16_t ts_small_parse_table[] = {\n" + numbers(new_small, 32) + "\n};\n"
    out += src[se:ms]
    out += "static const uint32_t ts_small_parse_table_map[] = {\n" + numbers(new_offsets, 16) + "\n};\n"
    out += src[me:]
    old = "#define LARGE_STATE_COUNT %d\n" % large
    assert old in out
    out = out.replace(old, "#define LARGE_STATE_COUNT %d\n" % KEEP_LARGE, 1)
    header = "/* Automatically @generated by tree-sitter */\n"
    assert out.startswith(header)
    out = header + "/* Parse tables compacted by vendor/tree-sitter-sequel/compact.py (C15). */\n" + out[len(header) :]
    with open(out_path, "w", encoding="utf-8", newline="\n") as f:
        f.write(out)


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit("usage: compact.py <upstream parser.c> <out parser.c>")
    main(sys.argv[1], sys.argv[2])
