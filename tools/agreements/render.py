# Renders an agreement crate's Cargo.toml and src/lib.rs from a Spec.
import os
import re
from decimal import Decimal
from pathlib import Path

from tools.agreements.spec import Spec, template_body


def package_name(spec: Spec) -> str:
    return re.sub(r"[^a-z0-9]+", "_", f"{spec.group}_{spec.name}".lower())


def cargo_toml(spec: Spec, crate_dir: Path, repo: Path) -> str:
    sdk_path = Path(os.path.relpath(Path(repo) / "switch_program_sdk", crate_dir)).as_posix()
    return f"""[workspace]

[package]
name = "{package_name(spec)}"
version = "0.1.0"
edition = "2024"

[lib]
crate-type = ["cdylib"]

[dependencies]
switch_program_sdk = {{ path = "{sdk_path}" }}

[profile.release]
opt-level = "s"
lto = true
strip = true
"""


def _rust_string(text: str) -> str:
    return '"' + text.replace("\\", "\\\\").replace('"', '\\"') + '"'


def _rust_number(value) -> str:
    if isinstance(value, Decimal) and value != value.to_integral_value():
        return str(value)
    return str(int(value))


def _doc_comment(doc: str) -> str:
    return "".join(f"//! {line}".rstrip() + "\n" for line in doc.split("\n"))


def _list_field(name: str, items: list) -> str:
    return f"    {name}: [\n" + "".join(f"        {item},\n" for item in items) + "    ],\n"


def lib_rs(spec: Spec) -> str:
    parties = ", ".join(_rust_string(party) for party in spec.parties)
    links = ", ".join(f"({', '.join(_rust_string(part) for part in link)})" for link in spec.links)
    terms = [f"({_rust_string(name)}, {_rust_string(unit)}, {_rust_number(value)})"
             for name, unit, value in spec.terms]
    reads = [_rust_string(line) for line in spec.reads]
    return (
        _doc_comment(spec.doc)
        + template_body(spec.kind).rstrip("\n") + "\n\n"
        + "switch_program_sdk::agreement_program! {\n"
        + "    settle: settle,\n"
        + f"    world: {spec.world},\n"
        + f"    parties: [{parties}],\n"
        + f"    links: [{links}],\n"
        + f"    cap: {spec.cap},\n"
        + f"    rounds: {spec.rounds},\n"
        + _list_field("terms", terms)
        + _list_field("reads", reads)
        + "}\n"
    )
