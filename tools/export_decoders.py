#!/usr/bin/env python3
"""Converts the decoder definitions of JMRI into data/decoders for Hradlo.

    git clone --depth 1 https://github.com/JMRI/JMRI.git
    python3 -I tools/export_decoders.py path/to/JMRI [output folder]

JMRI is distributed under the GNU GPL version 2, and so is the result. It is kept
as separate files that the application reads when it runs, see data/decoders/README.md.

definitions.bin is a row of gzip members: first the index, then the pages common to
all decoders, then one member for each family of decoders. The first line of the file
says how long they are. The members are served to the panel as they are.

Texts are "English\\u0001Czech" where JMRI (or the list below) has both versions, otherwise
just English. A CV reached through index registers is written as "31=16,32=0,257": what
to write first, then the CV.
"""

import collections
import gzip
import json
import re
import shutil
import subprocess
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

LANG = "{http://www.w3.org/XML/1998/namespace}lang"
XI = "{http://www.w3.org/2001/XInclude}include"
PREFIX = "http://jmri.org/xml/"
BYTE = "VVVVVVVV"
# modules on LocoNet that are not programmed as DCC decoders
OTHER_BUS = "LOCONET"
# an accessory decoder (a module for switches or signals) has its address in these CVs
MODULE_ADDRESS = (["1", "9"], ["513", "521"])


# common texts that JMRI does not have in Czech
CZECH = {
    "Off": "Vypnuto", "On": "Zapnuto", "off": "vypnuto", "on": "zapnuto",
    "Disabled": "Vypnuto", "Enabled": "Zapnuto", "None": "Nic", "No": "Ne", "Yes": "Ano",
    "Normal": "Normální", "Reverse": "Vzad", "Forward": "Vpřed", "Reversed": "Obráceně",
    "No effect": "Bez efektu", "Short address": "Krátká adresa", "Extended address": "Dlouhá adresa",
    "No function": "Bez funkce", "Default": "Výchozí", "Unused": "Nepoužito",
    "Basic": "Základní", "Advanced": "Pokročilé", "Lights": "Světla", "Sound": "Zvuk", "Brake": "Brzda",
    "Speed Table": "Rychlostní tabulka", "Function Map": "Přiřazení funkcí", "Function Output": "Výstupy funkcí",
    "Function Outputs": "Výstupy funkcí", "Function Settings": "Nastavení funkcí", "Outputs": "Výstupy",
    "Information": "Informace", "Decoder Information": "O dekodéru", "Settings": "Nastavení",
    "Read Me - IMPORTANT": "Čti nejdřív", "Analog Controls": "Analogový provoz", "Accel/Decel": "Zrychlení a brzdění",
    "Acceleration/Deceleration": "Zrychlení a brzdění", "Basic Speed Control": "Základní řízení rychlosti",
    "Speed Regulation": "Regulace rychlosti", "Sound Control": "Ovládání zvuku", "Volume": "Hlasitost",
    "Sound / Volume Control": "Zvuk a hlasitost", "Light Control": "Ovládání světel",
    "Lights and Functions": "Světla a funkce", "Miscellaneous": "Různé", "Random Sounds": "Náhodné zvuky",
    "Decoder Lock": "Zámek dekodéru", "Decoder Locking": "Zámek dekodéru", "Momentum": "Setrvačnost",
    "Start/Brake/Shunt": "Rozjezd, brzda, posun", "Shunt/Uncouple": "Posun a rozpojení", "Servos": "Serva",
    "Conditions for Outputs": "Podmínky výstupů", "Manufacturer ID": "Číslo výrobce", "Addresses & Modes": "Adresy a režimy",
}  # fmt: skip


BOTH = "\u0001"  # between the English and the Czech version, see web/definitions.js


class Skip(Exception):
    """This part of a definition can not be converted."""


class Source:
    def __init__(self, root):
        self.root = root / "xml"
        self.parsed = {}

    def parse(self, path):
        if path not in self.parsed:
            self.parsed[path] = self.include(ET.parse(path).getroot())
        return self.parsed[path]

    def include(self, element):
        for i, child in enumerate(list(element)):
            if child.tag == XI:
                href = child.get("href")
                if not href.startswith(PREFIX):
                    raise Skip(f"include {href}")
                path = (self.root / href[len(PREFIX) :]).resolve()
                if self.root.resolve() not in path.parents:
                    raise Skip(f"include {href}")
                # fragments are shared and never changed afterwards
                element[i] = self.parse(path)
            elif isinstance(child.tag, str):
                self.include(child)
        return element


def text(element, name, clean=str.strip):
    """A text as "English\\u0001Czech", or just one if both are the same, or None."""
    english = czech = None
    for child in element.findall(name):
        if child.get(LANG) == "cs":
            czech = czech or clean(child.text or "")
        elif child.get(LANG) is None:
            english = clean(child.text or "")
    if english is None and element.get(name) is not None:
        english = clean(element.get(name))
    czech = czech or CZECH.get(english, english)
    if english is None:
        return czech
    return english if czech == english else f"{english}{BOTH}{czech}"


def without_html(words):
    return re.sub(r"\s+", " ", re.sub(r"</?html>|<br ?/?>", " ", words)).strip()


def names(value):
    return [x for x in (value or "").split(",") if x]


def conditions(element, out):
    """Which models have this part."""
    if include := names(element.get("include")):
        out["i"] = include
    if exclude := names(element.get("exclude")):
        out["x"] = exclude
    return out


def qualifiers(element, out):
    found = [
        [q.findtext("variableref").strip(), q.findtext("relation").strip(), int(q.findtext("value"))]
        for q in element.findall("qualifier")
    ]
    if found:
        out["q"] = found
    return out


class Access:
    """How the family reaches its CVs, see ProgrammerFacadeSelector in JMRI."""

    def __init__(self, decoder):
        self.primary = self.secondary = None
        self.cv_first = True
        for programming in decoder.iter("programming"):
            for c in programming.findall("capability"):
                if c.findtext("name") == "Indexed CV access":
                    values = [p.text for p in c.findall("parameter")]
                    self.primary = values[0]
                    self.secondary = values[1] if len(values) > 1 else None
                    self.cv_first = len(values) < 3 or values[2] != "false"

    def one(self, cv):
        parts = cv.strip().split(".")
        if len(parts) == 1:
            index, target = [], parts[0]
        elif parts[0].startswith(("T2CV", "T3CV", "csOpSw")) or len(parts) > 3 or ";" in cv:
            raise Skip("access")
        elif self.cv_first:
            index, target = parts[1:], parts[0]
        else:
            index, target = parts[:-1], parts[-1]
        writes = []
        for register, value in zip((self.primary, self.secondary), index):
            if "=" in value:
                register, value = value.split("=")
            if register is None:
                raise Skip("access")
            writes.append((int(register), int(value)))
        numbers = [int(target)] + [r for r, _ in writes]
        if not all(1 <= n <= 1024 for n in numbers) or not all(0 <= v < 256 for _, v in writes):
            raise Skip("access")
        return "".join(f"{r}={v}," for r, v in writes) + str(int(target))

    def expand(self, cv):
        """CvUtil.expandCvList: lists 1,2 or 1.(3,4) and ranges 1-4 and 1:4"""
        m = re.fullmatch(r"([^(),\-:]*?)\(([^()]*)\)([^(),\-:]*?)", cv)
        before, inside, after = m.groups() if m else ("", cv, "")
        if not re.search(r"[(),\-:]", cv):
            return [self.one(cv)]
        if "," in inside:
            found = inside.split(",")
        elif m := re.fullmatch(r"(.*?)(\d+)-(\d+)(\D*?)", inside):
            a, b = int(m[2]), int(m[3])
            step = 1 if b >= a else -1
            found = [f"{m[1]}{n}{m[4]}" for n in range(a, b + step, step)]
        elif m := re.fullmatch(r"(.*?)(\d+):(-?\d+)(\D*?)", inside):
            a, n = int(m[2]), int(m[3])
            step = 1 if n >= 0 else -1
            found = [f"{m[1]}{x}{m[4]}" for x in range(a, a + n, step)]
        else:
            found = [inside]
        return [self.one(before + x + after) for x in found]


def mask_bits(mask):
    """Bits as a number, or ["r", radix] for a decimal digit."""
    if mask.isdigit():
        return ["r", int(mask)]
    if not re.fullmatch(r"[XV]+", mask):
        raise Skip("mask")
    return int(mask.replace("X", "0").replace("V", "1"), 2)


class Definition:
    def __init__(self, decoder, stats):
        self.access = Access(decoder)
        self.options = []
        self.option_ids = {}
        self.variables = []
        self.constants = []
        self.stats = stats
        if (v := decoder.find("variables")) is not None:
            self.walk(v, [], [])

    def walk(self, element, include, exclude):
        include = include + names(element.get("include"))
        exclude = exclude + names(element.get("exclude"))
        for v in element:
            if v.tag not in ("variable", "constant"):
                continue
            try:
                out = self.variable(v)
            except (Skip, ValueError, AttributeError) as e:
                self.stats[f"skipped: {e if isinstance(e, Skip) else type(e).__name__}"] += 1
                continue
            conditions(v, out)
            if include or "i" in out:
                out["i"] = sorted(set(include + out.get("i", [])))
            if exclude or "x" in out:
                out["x"] = sorted(set(exclude + out.get("x", [])))
            for key, name in (("minFn", "mf"), ("minOut", "mo")):
                if v.get(key):
                    out[name] = int(v.get(key))
            self.variables.append(out)
        for v in element.findall("variables"):
            self.walk(v, include, exclude)

    def choices(self, element):
        out, value = [], 0
        for e in element:
            if e.tag == "enumChoice":
                if e.get("value") is not None:
                    value = int(e.get("value"))
                out.append([text(e, "choice") or "", value])
                value += 1
            elif e.tag == "enumChoiceGroup":
                inner, value = self.group(e, value)
                out.append([text(e, "name") or "", inner])
            else:
                continue
            if c := conditions(e, {}):
                out[-1].append(c)
        return out

    def group(self, element, value):
        # numbers without a value continue across groups
        out = []
        for e in element:
            if e.tag == "enumChoice":
                if e.get("value") is not None:
                    value = int(e.get("value"))
                out.append([text(e, "choice") or "", value])
                value += 1
            elif e.tag == "enumChoiceGroup":
                inner, value = self.group(e, value)
                out.append([text(e, "name") or "", inner])
            else:
                continue
            if c := conditions(e, {}):
                out[-1].append(c)
        return out, value

    def shared(self, choices):
        key = json.dumps(choices)
        if key not in self.option_ids:
            self.option_ids[key] = len(self.options)
            self.options.append(choices)
        return self.option_ids[key]

    def variable(self, v):
        label = text(v, "label")
        # variables are known by their English names
        item = v.get("item") or label and label.split(BOTH)[0]
        out = {"n": item}
        if label is not None and label != item:
            out["l"] = label
        if comment := text(v, "tooltip") or text(v, "comment"):
            out["h"] = comment
        if v.tag == "constant":
            out["t"] = "const"
            out["d"] = int(v.get("default", 0))
            return qualifiers(v, out)
        for key in ("readOnly", "infoOnly", "writeOnly", "opsOnly"):
            if v.get(key) == "yes":
                out[{"readOnly": "ro", "infoOnly": "ro", "writeOnly": "wo", "opsOnly": "om"}[key]] = 1
        cv, mask = v.get("CV", ""), v.get("mask", BYTE)
        kinds = [e for e in v if e.tag.endswith("Val")]
        if not kinds:
            raise Skip("kind")
        e = kinds[0]
        numbers = {
            k: int(e.get(k), 16 if e.tag == "hexVal" and k in ("min", "max") else 10)
            for k in ("min", "max", "offset", "factor")
            if e.get(k) is not None and e.tag != "splitTextVal"
        }
        if v.get("default") is not None and v.get("default").lstrip("-").isdigit():
            out["d"] = int(v.get("default"))
        kind = e.tag[:-3]
        out["t"] = {"dec": "n", "hex": "x", "enum": "e", "composite": "k", "speedTable": "st",
                    "longAddress": "la", "shortAddress": "sa"}.get(kind, kind)  # fmt: skip
        if kind in ("dec", "hex", "enum", "shortAddress"):
            if mask == BYTE and numbers.get("max", 255) > 255:
                raise Skip("too big for one CV")
            out["c"] = self.access.expand(cv or ("1" if kind == "shortAddress" else ""))
            if len(out["c"]) > 1:
                raise Skip("list of CVs")
            out["m"] = mask_bits(mask)
        elif kind == "longAddress":
            # the higher part has two more bits that are always set
            out["c"], out["m"] = ["18", "17"], [0xFF, 0x3F]
        elif kind == "speedTable":
            n = int(e.get("entries", 28))
            out["c"] = [self.access.one(str(int(cv) + i)) for i in range(n)]
            if e.get("mfx") == "yes":
                out["mfx"] = 1
        elif kind.startswith("split"):
            out["c"] = self.access.expand(cv)
            masks = mask.split(" ")
            if e.get("highCV") and len(out["c"]) == 1 and not re.search(r"[(),\-:]", cv):
                out["c"].append(self.access.one(e.get("highCV")))
                masks = [masks[0], e.get("upperMask", BYTE)]
            bits = [mask_bits(masks[min(i, len(masks) - 1)]) for i in range(len(out["c"]))]
            if any(b != 0xFF for b in bits):
                if any(not isinstance(b, int) for b in bits):
                    raise Skip("mask")
                out["m"] = bits
            if kind == "splitText":
                for key in ("match", "termByte", "padByte"):
                    if e.get(key) is not None:
                        out[key] = e.get(key)
            elif kind == "splitDateTime":
                for key in ("base", "factor", "unit", "display"):
                    if e.get(key) is not None:
                        out[key] = e.get(key)
        elif kind != "composite":
            raise Skip(kind)
        if out.get("m") == 0xFF:
            del out["m"]
        for key, usual in (("min", 0), ("max", None), ("offset", 0), ("factor", 1)):
            if key in numbers and numbers[key] != usual:
                out[key] = numbers[key]
        if kind in ("enum", "splitEnum"):
            out["o"] = self.shared(self.choices(e))
        if kind == "composite":
            out["o"] = self.shared(
                [
                    [text(c, "choice") or "", [[s.get("label"), int(s.get("value"))] for s in c.findall("compositeSetting")]]
                    + ([k] if (k := conditions(c, {})) else [])
                    for c in e.iter("compositeChoice")
                ]
            )
        return qualifiers(v, out)


def layout(element, stats):
    """Contents of a page; spacers are left out."""
    out = []
    for e in element:
        if not isinstance(e.tag, str):
            continue
        item = None
        if e.tag == "display":
            item = {"v": e.get("item")}
            if (label := text(e, "label")) is not None:
                item["l"] = label
            if e.get("format"):
                item["f"] = e.get("format")
            if hint := text(e, "tooltip"):
                item["h"] = hint
            if e.get("viewOnly") == "yes":
                item["ro"] = 1
        elif e.tag in ("label", "soundlabel"):
            words = text(e, "text", without_html) if e.tag == "label" else None
            if words:
                item = {"t": words}
        elif e.tag == "separator":
            item = {"s": 1}
        elif e.tag in ("column", "row", "group"):
            inner = layout(e, stats)
            if inner:
                item = {{"column": "c", "row": "r", "group": "u"}[e.tag]: inner}
        elif e.tag == "grid":
            inner = grid(e, e.attrib, stats)
            if inner:
                item = {"g": inner}
        elif e.tag == "fnmapping":
            item = {"fn": 1}
        elif e.tag == "dccaddress":
            item = {"a": 1}
        elif e.tag not in ("qualifier", "name", "cvtable", "griditem"):
            stats[f"page element {e.tag}"] += 1
        if item is not None:
            try:
                qualifiers(e, item)
            except (AttributeError, ValueError):
                stats["bad qualifier on a page"] += 1
            out.append(conditions(e, item))
    # separators at the ends or two in a row are of no use
    clean = []
    for item in out:
        if "s" in item and (not clean or "s" in clean[-1]):
            continue
        clean.append(item)
    while clean and "s" in clean[-1]:
        clean.pop()
    return clean


def grid(element, outer, stats):
    out = []
    for e in element:
        if e.tag == "griditem":
            both = {**outer, **e.attrib}
            item = {"n": layout(e, stats)}
            for key, name in (("gridx", "gx"), ("gridy", "gy"), ("gridwidth", "gw"), ("gridheight", "gh")):
                value = both.get(key)
                if value is None:
                    continue
                item[name] = int(value) if value.isdigit() else {"CURRENT": "="}.get(value, "+")
            try:
                qualifiers(e, item)
            except (AttributeError, ValueError):
                stats["bad qualifier on a page"] += 1
            out.append(conditions(e, item))
        elif e.tag == "group":
            out.append(conditions(e, {"u": grid(e, outer, stats)}))
    return out


def pages(elements, stats):
    out = []
    for pane in elements:
        body = layout(pane, stats)
        if body:
            page = {"n": text(pane, "name") or "", "e": pane.get("name") or pane.findtext("name") or "", "b": body}
            out.append(qualifiers(pane, conditions(pane, page)))
    return out


def versions(element):
    out = []
    low, high = element.get("lowVersionID"), element.get("highVersionID")
    if low or high:
        out.append([int(low or high), int(high or low)])
    for v in element.findall("versionCV"):
        low, high = v.get("lowVersionID"), v.get("highVersionID")
        if low or high:
            out.append([int(low or high), int(high or low)])
    return out


def outputs(elements):
    """Column headings of the function map, FnMapPanel.configOutputs in JMRI."""
    out = []
    for e in elements:
        if e.tag == "outputs":
            out += outputs(e)
        elif e.tag == "output":
            out.append([e.get("name"), text(e, "label") or ""])
    return out


def family(root, stats):
    decoder = root.find("decoder")
    if decoder is None or (f := decoder.find("family")) is None:
        raise Skip("no family")
    modes = [m.text or "" for p in decoder.iter("programming") for m in p.findall("mode")]
    if any(m.startswith(OTHER_BUS) for m in modes):
        raise Skip("module on LocoNet")
    d = Definition(decoder, stats)
    result = {"family": f.get("name"), "maker": f.get("mfg"), "models": []}
    for m in f.findall("model"):
        model = {"n": m.get("model"), "v": versions(m) or versions(f)}
        for key, name in (("numFns", "fns"), ("numOuts", "outs")):
            if m.get(key, "").isdigit():
                model[name] = int(m.get(key))
        if p := (m.get("productID") or f.get("productID")):
            model["p"] = p
        if m.get("show") == "no":
            model["hidden"] = 1
            if m.get("replacementModel"):
                model["new"] = [m.get("replacementFamily") or f.get("name"), m.get("replacementModel")]
        if m.get("extFnsESU"):
            model["esu"] = "V5" if m.get("extFnsESU") == "V5" else "V4"
        if out := outputs(list(f)) + outputs(list(m)):
            model["out"] = out
        result["models"].append(model)
    if not result["models"]:
        raise Skip("no models")
    a = d.access
    result["access"] = [a.primary, a.secondary, a.cv_first] if a.primary else None
    result["vars"] = d.variables
    result["opts"] = d.options
    result["pages"] = pages(root.findall("pane"), stats)
    resets = []
    for r in decoder.iter("factReset"):
        try:
            resets.append([text(r, "label") or "", d.access.one(r.get("CV")), int(r.get("default"))])
        except (Skip, ValueError, TypeError, AttributeError):
            stats["skipped: reset"] += 1
    if resets:
        result["resets"] = resets
    if (
        "stationary" in (e.get("type") for e in [f, *f.findall("model")])
        or any(m.startswith("OPSACC") for m in modes)
        or any(v.get("c") in MODULE_ADDRESS for v in d.variables)
    ):
        result["module"] = 1
    p = decoder.find("programming")
    if p is not None and p.get("direct") == "no":
        result["nodirect"] = 1
    return result


def pack(value):
    data = json.dumps(value, ensure_ascii=False, separators=(",", ":")).encode()
    return gzip.compress(data, 9, mtime=0), len(data)


def main():
    root = Path(sys.argv[1])
    default = Path(__file__).resolve().parent.parent / "data" / "decoders"
    target = Path(sys.argv[2]) if len(sys.argv) > 2 else default
    source, stats = Source(root), collections.Counter()
    makers = {
        m.get("mfg"): int(m.get("mfgID"))
        for m in ET.parse(root / "xml" / "nmra_mfg_list.xml").getroot().iter("manufacturer")
        if m.get("mfgID")
    }
    members, index, plain = [], [], 0
    for path in sorted((root / "xml" / "decoders").glob("*.xml")):
        try:
            f = family(source.parse(path), stats)
        except Skip as e:
            stats[f"file left out: {e}"] += 1
            continue
        data, size = pack(f)
        plain += size
        members.append(data)
        index.append(
            {
                "f": f["family"],
                "m": f["maker"],
                "id": makers.get(f["maker"]),
                "a": f["access"],
                "models": [{k: m[k] for k in ("n", "v", "p", "hidden", "new") if k in m} for m in f["models"]],
            }
        )
        if "module" in f:
            index[-1]["module"] = 1
            stats["families of modules"] += 1
        stats["families"] += 1
        stats["models"] += len(f["models"])
        stats["variables"] += len(f["vars"])
    programmer = source.parse(root / "xml" / "programmers" / "Comprehensive.xml")
    common = pages(programmer.find("programmer").findall("pane"), stats)
    commit = subprocess.run(
        ["git", "-C", root, "log", "-1", "--format=%h of %cs"], capture_output=True, text=True, check=False
    ).stdout.strip()
    head = [pack({"source": f"JMRI {commit}", "families": index})[0], pack(common)[0]]
    members = head + members
    target.mkdir(parents=True, exist_ok=True)
    lengths = " ".join(str(len(m)) for m in members)
    (target / "definitions.bin").write_bytes(f"HRADLO1 {lengths}\n".encode() + b"".join(members))
    shutil.copyfile(root / "xml" / "COPYING", target / "COPYING")
    for k, n in stats.most_common():
        print(f"{n:8} {k}")
    print(f"{sum(map(len, members)) / 1e6:.1f} MB, unpacked {plain / 1e6:.1f} MB, source JMRI {commit}")


if __name__ == "__main__":
    main()
