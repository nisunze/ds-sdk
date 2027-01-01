"""The README's examples, held to the kit: each `ds` line to the command it runs, as `commands` or a fixture's manifest
declares it, and the worked example of a kind to a file that declares one. `tests.sh` runs it; it runs no `ds`."""
import json, re, shlex, unittest
from pathlib import Path

KIT = Path(__file__).resolve().parent.parent
# What a line says for itself, beside its command's arguments (`SHELL_PROPERTIES`, core/door/manifest/src/check.rs).
LINES_OWN = {"output", "confirm", "help", "mcp", "language", "wait"}


def commands():
    """Every command a line may run, by its id: the core's and the fixtures' own."""
    said = [json.loads(at.read_text("utf-8")) for at in KIT.glob("commands/*.json")]
    said += [json.loads(at.read_text("utf-8"))["commands"] for at in KIT.glob("core/fixtures/*/manifest.json")]
    return {one["id"]: one for many in said if isinstance(many, list) for one in many if "id" in one}


def faults(text):
    """What is wrong in a text's examples, in words."""
    known, found = commands(), []
    lines = re.findall(r"^ds .+$|(?<=`)ds [^`\n]+(?=`)", text, re.M)
    if not lines:
        found.append("no `ds` line is found")
    for line in lines:
        words = shlex.split(line, comments=True)[1:]
        first = next((at for at, word in enumerate(words) if word.startswith("--")), len(words))
        given = {word[2:].replace("-", "_") for word in words[first:] if word.startswith("--")}
        command = known.get(".".join(words[:first]))
        if command is None:
            found.append(f"{line}: no such command")
            continue
        takes = command["arguments"]
        found += [f"{line}: no argument {name}" for name in given - set(takes.get("properties", {})) - LINES_OWN]
        found += [f"{line}: {name} is required" for name in takes.get("required", []) if not given & {name, "help"}]
        if command["confirmation"] == "required" and not given & {"confirm", "help"}:
            found.append(f"{line}: needs --confirm")
    kind = re.search(r"^\| `([^`]+)` \|[^|\n]*worked example of a kind", text, re.M)
    if not kind:
        found.append("no worked example of a kind is named")
    elif not (KIT / kind[1]).is_file() or '"kinds":' not in (KIT / kind[1]).read_text("utf-8"):
        found.append(f"{kind[1]}: called the worked example of a kind, and declares none")
    return found


class Readme(unittest.TestCase):
    def test_save_facts_match_the_conforming_note(self):
        spec = (KIT / "core/docs/public-plugin-specification.md").read_text("utf-8")
        row, = (line for line in spec.splitlines() if line.startswith("| `model.save {"))
        example = (KIT / "core/door/conformance/src/note.rs").read_text("utf-8")
        facts, = re.findall(r'_ => json!\(\{ ("manifest_model_id".*?) \}\)', example)
        fields = re.findall(r'"(\w+)":', facts)
        self.assertEqual(fields, ["manifest_model_id", "model_schema_version", "engine_version"])
        for field in fields:
            self.assertIn(f"`{field}`", row)
        self.assertIn("Omit `manifest_model_revision`", row)

    def test_guide_links_and_catalog_snapshot(self):
        for page in ["README.md", "DEVELOPERS.md", "MAINTAINING.md", "TRUST.md",
                     "core/docs/public-plugin-specification.md", "tools/frozen/README.md"]:
            doc = KIT / page
            links = re.findall(r"\]\(([^)]+)\)", doc.read_text("utf-8"))
            self.assertTrue(links, page)
            for link in links:
                if link.startswith("https://"):
                    continue
                file, _, anchor = link.partition("#")
                target = (doc.parent / file).resolve()
                self.assertTrue(target.is_relative_to(KIT) and target.exists(), (page, link))
                if anchor:
                    headings = re.findall(r"^#+ (.+)$", target.read_text("utf-8"), re.M)
                    self.assertIn(anchor, [h.lower().replace(" ", "-") for h in headings])
        index = json.loads((KIT / "commands/index.json").read_text("utf-8"))
        readme = (KIT / "README.md").read_text("utf-8")
        self.assertIn(f"{index['commands']} commands from build `{index['written_by']}`", readme)

    def test_public_model_commands_and_required_arguments(self):
        spec = (KIT / "core/docs/public-plugin-specification.md").read_text("utf-8")
        section = spec.split("### What every model has", 1)[1].split("### A working copy", 1)[0]
        examples = dict(re.findall(r"`((?:model|artifact)\.[a-z_]+) \{([^}]+)\}`", section))
        catalog = commands()
        for name in ("model.open", "model.revision", "artifact.keep", "artifact.list"):
            self.assertIn(name, examples)
            self.assertEqual(examples[name].split(", "), catalog[name]["arguments"]["required"])
        for name in re.findall(r"`((?:model|artifact)\.[a-z_]+)(?: |`)", section):
            self.assertIn(name, catalog, name)

    def test_frozen_coverage_matches_the_specification(self):
        fixtures = list(KIT.glob("tools/frozen/manifests/*/*.json"))
        self.assertTrue(fixtures)
        spec = (KIT / "core/docs/public-plugin-specification.md").read_text("utf-8")
        has_kinds = any("kinds" in json.loads(path.read_text("utf-8")) for path in fixtures)
        self.assertEqual("frozen manifests do not declare `kinds`" in spec, not has_kinds)
        self.assertNotIn("Every door addition is frozen", spec)

    def test_its_examples_are_as_the_kit_declares_them(self):
        self.assertEqual(faults((KIT / "README.md").read_text("utf-8")), [])

    def test_a_wrong_example_is_told(self):
        right = ("| `core/door/conformance/src/note.rs` | The worked example of a kind |\n"
                 "Type `ds echo say --text hello` or `ds plugin remove --help`.\n"
                 "ds plugin remove --plugin echo --confirm  # asked first\n")
        self.assertEqual(faults(right), [])
        for was, now, told in [
            (" --confirm", "", "needs --confirm"),
            ("echo say", "echo shout", "no such command"),
            ("--plugin", "--id", "no argument id"),
            (" --text hello", "", "text is required"),
            ("door/conformance/src/note.rs", "fixtures/model-plugin/manifest.json", "declares none"),
            ("door/conformance/src/note.rs", "fixtures", "declares none"),
            ("worked example", "sample", "no worked example"),
        ]:
            with self.subTest(now=now, told=told):
                self.assertEqual([told in fault for fault in faults(right.replace(was, now))], [True])
        self.assertEqual(len(faults("")), 2)


if __name__ == "__main__":
    unittest.main()
