#!/usr/bin/env python3
"""The characters a reader cannot see, from the Unicode Character Database.

SPEC.md section 2.10 lists the characters that are rejected in a source file because
they cannot be seen. This script derives that list from the database, so that the table
of the spec need not be taken on trust, and can be checked again when Unicode moves.

    python3 scripts/hidden_set.py UCD_DIR            print the ranges
    python3 scripts/hidden_set.py UCD_DIR --check    compare them with SPEC.md; exit 1
                                                     when the two differ

UCD_DIR holds three files of one version of the database, as published under
https://www.unicode.org/Public/<version>/ucd/ :

    UnicodeData.txt  DerivedCoreProperties.txt  PropList.txt

The script reads files and nothing else: it does not fetch them. It needs python3 and
its standard library only. Cargo and the tests never run it; the tests hold the code to
the table of the spec (`erilaz-core`, `the_hidden_characters_are_those_of_the_table_of_
spec_md`), and this script holds the table to the database.

The set is the union of:

* the control characters (general category Cc);
* the format characters (Cf) that are not Prepended_Concatenation_Mark. Those marks, as
  U+0600, are written before a number and are seen;
* the line and paragraph separators (Zl, Zp);
* every Default_Ignorable_Code_Point, with the code points reserved for more of them.
"""

import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def property_set(path, wanted):
    """The code points that a property file gives the property `wanted`."""
    out = set()
    with open(path, encoding="utf-8") as lines:
        for line in lines:
            line = line.split("#")[0].strip()
            if not line:
                continue
            fields = [field.strip() for field in line.split(";")]
            if len(fields) < 2 or fields[1] != wanted:
                continue
            first, _, last = fields[0].partition("..")
            out.update(range(int(first, 16), int(last or first, 16) + 1))
    return out


def categories(path):
    """Code point to general category. UnicodeData.txt gives a large block as two
    lines, `<…, First>` and `<…, Last>`."""
    out = {}
    first = 0
    with open(path, encoding="utf-8") as lines:
        for line in lines:
            fields = line.rstrip("\n").split(";")
            point = int(fields[0], 16)
            if fields[1].endswith(", First>"):
                first = point
            elif fields[1].endswith(", Last>"):
                for inside in range(first, point + 1):
                    out[inside] = fields[2]
            else:
                out[point] = fields[2]
    return out


def as_ranges(points):
    out = []
    for point in sorted(points):
        if out and out[-1][1] + 1 == point:
            out[-1][1] = point
        else:
            out.append([point, point])
    return [(first, last) for first, last in out]


def hidden(ucd):
    cats = categories(os.path.join(ucd, "UnicodeData.txt"))
    ignorable = property_set(
        os.path.join(ucd, "DerivedCoreProperties.txt"), "Default_Ignorable_Code_Point"
    )
    before_a_number = property_set(
        os.path.join(ucd, "PropList.txt"), "Prepended_Concatenation_Mark"
    )
    controls = {point for point, cat in cats.items() if cat == "Cc"}
    formats = {point for point, cat in cats.items() if cat == "Cf"}
    separators = {point for point, cat in cats.items() if cat in ("Zl", "Zp")}
    return controls | (formats - before_a_number) | separators | ignorable, cats


def spec_ranges():
    """The rows of the table of SPEC.md section 2.10."""
    with open(os.path.join(ROOT, "SPEC.md"), encoding="utf-8") as spec:
        text = spec.read()
    section = text.split("### 2.10 ", 1)[1].split("\n## ", 1)[0]
    out = []
    for first, last in re.findall(
        r"^\| U\+([0-9A-F]+)(?: to U\+([0-9A-F]+))? \|", section, flags=re.M
    ):
        out.append((int(first, 16), int(last or first, 16)))
    return out


def show(first, last):
    if first == last:
        return f"U+{first:04X}"
    return f"U+{first:04X} to U+{last:04X}"


def main():
    args = [arg for arg in sys.argv[1:] if not arg.startswith("--")]
    if len(args) != 1:
        print(__doc__)
        return 2
    ucd = args[0]
    points, cats = hidden(ucd)
    ranges = as_ranges(points)
    with open(os.path.join(ucd, "DerivedCoreProperties.txt"), encoding="utf-8") as f:
        version = f.readline().strip().lstrip("# ")
    print(f"{version}: {len(points)} code points in {len(ranges)} ranges")
    if "--check" in sys.argv:
        spec = spec_ranges()
        if spec == ranges:
            print(f"SPEC.md section 2.10 lists the same {len(spec)} ranges")
            return 0
        for row in sorted(set(spec) - set(ranges)):
            print(f"only in SPEC.md:      {show(*row)}")
        for row in sorted(set(ranges) - set(spec)):
            print(f"only in the database: {show(*row)}")
        return 1
    for first, last in ranges:
        kinds = sorted({cats.get(point, "Cn") for point in range(first, last + 1)})
        print(f"{show(first, last):22} {last - first + 1:5}  {'/'.join(kinds)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
