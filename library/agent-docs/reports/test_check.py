"""Tests of check.py:  python -I -m unittest discover -s <this folder> -p test_check.py"""
import io, json, os, sys, tempfile, unittest, contextlib

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import check  # noqa: E402

DATE = "*2026-12-19 · #169 sub*"


class Reports(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.reports = os.path.join(self.tmp.name, "Make Alive", "reports")  # a space, like Make Alive
        os.makedirs(self.reports)

    def tearDown(self):
        self.tmp.cleanup()

    def pic(self, folder, name):
        """Write a picture into reports/images/<folder>/ and return its path as a report cites it."""
        d = os.path.join(self.reports, "images", folder)
        os.makedirs(d, exist_ok=True)
        with open(os.path.join(d, name), "wb") as f:
            f.write(b"\x89PNG")
        return f"images/{folder}/{name}".replace(" ", "%20")

    def write(self, name, text):
        p = os.path.join(self.reports, name)
        with open(p, "w", encoding="utf-8") as f:
            f.write(text)
        return p

    def problems(self, name, text):
        return check.check_file(self.write(name, text))

    def single(self, title="City Terrain", date=DATE, body=None):
        a, b = self.pic("city_terrain", "before.png"), self.pic("city_terrain", "after.png")
        if body is None:
            body = (f"![Before — 1,230 buildings]({a})\n\n## Pictures\n\n{DATE}\n\n````carousel\n![Before — sparse]({a})\n"
                    f"<!-- slide -->\n![After — dense]({b})\n````\n\n## Results\n\n{DATE}\n\n| Check | Result |\n|---|---|\n"
                    f"| `errors` | **`0`** |\n\n## Notes\n\n*2026-12-18 · Antigravity*\n\n1. **Next:** fill the ring.\n")
        return f"# {title}\n\n{date}\n\nLead with **2,332** buildings.\n\n{body}"

    def broad(self, listing=None, second="*2026-12-18 · Antigravity*"):
        s, t = self.pic("city_maps", "sheet.png"), self.pic("city_maps", "after.png")
        u = self.pic("city_maps", "before.png")
        if listing is None:
            listing = ("- **Streets And Rivers** · 2026-12-19 — streets done\n"
                       "- **City Terrain** · 2026-12-18 — terrain done\n")
        return (f"# City Maps\n\n{DATE}\n\nWhere the maps stand.\n\n{listing}\n## Streets And Rivers\n\n{DATE}\n\nLead.\n\n"
                f"![Sheet — six shots]({s})\n\n### Results\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n---\n\n"
                f"## City Terrain\n\n{second}\n\nLead.\n\n![Before — sparse]({u})\n\n### Pictures\n\n"
                f"````carousel\n![Before — sparse]({u})\n<!-- slide -->\n![After — dense]({t})\n````\n\n### Notes\n\n1. **x:** y\n")

    def assertProblem(self, problems, word):
        self.assertTrue(any(word in p for p in problems), f"no problem about {word!r} in {problems}")

    def test_good_single_report(self):
        self.assertEqual(self.problems("city_terrain.md", self.single()), [])

    def test_good_broad_report(self):
        self.assertEqual(self.problems("city_maps.md", self.broad()), [])

    def test_title_too_long(self):
        self.assertProblem(self.problems("maribrook_seed_710684_barkhead_density.md",
                                         self.single("Maribrook Seed 710684 Barkhead Density")), "title")

    def test_title_with_code_or_subtitle(self):
        self.assertProblem(self.problems("city.md", self.single("City `710684`")), "title")
        self.assertProblem(self.problems("city.md", self.single("City — Density")), "title")

    def test_file_name_follows_title(self):
        self.assertProblem(self.problems("terrain.md", self.single()), "file name")

    def test_date_line(self):
        self.assertProblem(self.problems("city_terrain.md", self.single(date="Lead first.")), "date")

    def test_every_h2_has_its_own_date_line(self):
        body = "## Results\n\n| a | b |\n|---|---|\n| 1 | 2 |\n"
        self.assertProblem(self.problems("city_terrain.md", self.single(body=body)), "own date line")
        self.assertEqual(self.problems("city_terrain.md", self.single(body=f"## Results\n\n{DATE}\n\nok\n")), [])

    def test_top_date_is_the_newest(self):
        body = "## Results\n\n*2026-12-20 · #170 main*\n\nlater\n"
        self.assertProblem(self.problems("city_terrain.md", self.single(body=body)), "newest")

    def test_h2_names_are_short_and_never_twice(self):
        body = f"## Notes\n\n{DATE}\n\na\n\n## Notes\n\n{DATE}\n\nb\n"
        self.assertProblem(self.problems("city_terrain.md", self.single(body=body)), "twice")
        body = f"## Seeded Farm Patterns `#01` — Report\n\n{DATE}\n\na\n"
        self.assertProblem(self.problems("city_terrain.md", self.single(body=body)), "## heading")

    def test_relative_paths_only(self):
        self.pic("city_terrain", "a.png")
        absolute = "/" + os.path.join(self.reports, "images", "city_terrain", "a.png").replace("\\", "/").replace(" ", "%20")
        for path in (absolute, absolute[1:], "file:///" + absolute[1:], "images\\city_terrain\\a.png",
                     "images/city terrain/a.png", "../reports/images/city_terrain/a.png", "images/a.png",
                     "./images/city_terrain/a.png"):
            self.assertNotEqual(self.problems("city_terrain.md", self.single(body=f"![A — b]({path})\n")), [], path)
        self.assertEqual(self.problems("city_terrain.md", self.single(body="![A — b](images/city_terrain/a.png)\n")), [])

    def test_space_written_as_percent_20(self):
        path = self.pic("city_terrain", "a b.png")
        self.assertEqual(path, "images/city_terrain/a%20b.png")
        self.assertEqual(self.problems("city_terrain.md", self.single(body=f"![A — b]({path})\n")), [])

    def test_pictures_live_in_the_reports_own_folder(self):
        other = self.pic("streets_and_rivers", "sheet.png")
        self.assertProblem(self.problems("city_terrain.md", self.single(body=f"![Sheet — six shots]({other})\n")),
                           "own folder images/city_terrain/")
        second = self.pic("city_terrain_2", "a.png")  # a folder never gets a _2: it is the file's
        self.assertProblem(self.problems("city_terrain.md", self.single(body=f"![A — b]({second})\n")), "own folder")
        own = self.pic("city_terrain", "sheet.png")
        self.assertEqual(self.problems("city_terrain.md", self.single(body=f"![Sheet — six shots]({own})\n")), [])

    def test_carousel_pictures_live_in_the_reports_own_folder(self):
        a, b = self.pic("city_terrain", "a.png"), self.pic("farm_plots", "b.png")
        body = f"![Sheet — all]({a})\n\n````carousel\n![A — b]({a})\n<!-- slide -->\n![B — c]({b})\n````\n"
        problems = self.problems("city_terrain.md", self.single(body=body))
        self.assertEqual(len(problems), 1, problems)
        self.assertProblem(problems, "images/farm_plots/b.png")

    def test_merged_section_keeps_no_path_of_its_source(self):
        # a section merged into city_maps.md still citing its old folder fails, in the file and in the folder check
        old = self.pic("city_terrain", "old.png")
        text = self.broad().replace("![Sheet — six shots](images/city_maps/sheet.png)", f"![Sheet — six shots]({old})")
        self.assertProblem(self.problems("city_maps.md", text), "own folder images/city_maps/")
        code, out = self.run_main([self.reports])
        self.assertEqual(code, 1)
        self.assertIn("images/city_terrain/old.png", out)

    def test_missing_picture(self):
        path = self.pic("city_terrain", "a.png").replace("a.png", "gone.png")
        self.assertProblem(self.problems("city_terrain.md", self.single(body=f"![A — b]({path})\n")), "missing")

    def test_empty_caption(self):
        path = self.pic("city_terrain", "a.png")
        self.assertProblem(self.problems("city_terrain.md", self.single(body=f"![]({path})\n")), "caption")

    def test_headings(self):
        self.assertProblem(self.problems("city_terrain.md", self.single(body="#### Deep\n")), "####")
        self.assertProblem(self.problems("city_terrain.md", self.single(body="# Second\n")), "one #")
        self.assertProblem(self.problems("city_terrain.md", self.single(body="### Orphan\n")), "###")
        fenced = "```\n# not a heading\n#### nor this\n```\n"
        self.assertEqual(self.problems("city_terrain.md", self.single(body=fenced)), [])

    def test_carousels(self):
        a, b = self.pic("city_terrain", "a.png"), self.pic("city_terrain", "b.png")
        hero = f"![Sheet — all]({a})\n\n"
        one = f"{hero}````carousel\n![A — b]({a})\n````\n"
        no_slide = f"{hero}````carousel\n![A — b]({a})\n![B — c]({b})\n````\n"
        open_end = f"{hero}````carousel\n![A — b]({a})\n<!-- slide -->\n![B — c]({b})\n"
        text_in = f"{hero}````carousel\n![A — b]({a})\n<!-- slide -->\nwords\n![B — c]({b})\n````\n"
        no_hero = f"````carousel\n![A — b]({a})\n<!-- slide -->\n![B — c]({b})\n````\n"
        for body in (one, no_slide, open_end, text_in, no_hero):
            self.assertProblem(self.problems("city_terrain.md", self.single(body=body)), "carousel")

    def test_broad_carousel_needs_a_hero_in_its_own_section(self):
        text = self.broad().replace("![Before — sparse](images/city_maps/before.png)\n\n### Pictures", "### Pictures")
        self.assertProblem(self.problems("city_maps.md", text), "hero")

    def test_broad_lead_lists_its_sections(self):
        self.assertProblem(self.problems("city_maps.md", self.broad(listing="")), "section list")
        wrong_date = "- **Streets And Rivers** · 2026-12-19 — a\n- **City Terrain** · 2026-12-17 — b\n"
        self.assertProblem(self.problems("city_maps.md", self.broad(listing=wrong_date)), "section list")
        wrong_order = "- **City Terrain** · 2026-12-18 — b\n- **Streets And Rivers** · 2026-12-19 — a\n"
        self.assertProblem(self.problems("city_maps.md", self.broad(listing=wrong_order)), "section list")

    def test_broad_sections_newest_on_top(self):
        listing = "- **Streets And Rivers** · 2026-12-19 — a\n- **City Terrain** · 2026-12-19 — b\n"
        self.assertEqual(self.problems("city_maps.md", self.broad(listing=listing, second=DATE)), [])
        text = self.broad().replace("## Streets And Rivers\n\n" + DATE, "## Streets And Rivers\n\n*2026-12-17 · x*")
        text = text.replace("· 2026-12-19 — streets", "· 2026-12-17 — streets")
        self.assertProblem(self.problems("city_maps.md", text), "newest on top")

    def test_usage_is_not_listed(self):
        text = self.broad() + f"\n## Usage\n\n{DATE}\n\nmain 40%\n"
        self.assertEqual(self.problems("city_maps.md", text), [])

    def run_main(self, args):
        with contextlib.redirect_stdout(io.StringIO()) as out:
            code = check.main(args)
        return code, out.getvalue()

    def test_folder_mode_and_exit_code(self):
        self.write("city_terrain.md", self.single())
        self.assertEqual(self.run_main([self.reports])[0], 0)
        self.write("terrain.md", self.single())
        self.assertEqual(self.run_main([self.reports])[0], 1)

    def test_folder_lists_uncited_pictures_and_stray_files(self):
        self.write("city_terrain.md", self.single())
        self.pic("old_topic", "left.png")
        code, out = self.run_main([self.reports])
        self.assertEqual(code, 1)
        self.assertIn("left.png", out)
        self.assertIn("no report cites", out)
        os.remove(os.path.join(self.reports, "images", "old_topic", "left.png"))
        self.write("city_terrain.md.metadata.json", "{}")
        self.write("city_terrain.html", "<p>")
        code, out = self.run_main([self.reports])
        self.assertEqual(code, 1)
        self.assertIn("metadata.json", out)
        self.assertIn("city_terrain.html", out)

    def test_json_alongside(self):
        self.write("city_terrain.md", self.single())
        self.write("city_terrain.json", json.dumps({"City Terrain": {"buildings": 2332}, "Results": {}}))
        self.assertEqual(self.run_main([self.reports])[0], 0)
        self.write("city_terrain.json", json.dumps({"Farms": {}}))
        self.assertIn("key 'Farms'", self.run_main([self.reports])[1])
        self.write("city_terrain.json", "[1, 2")
        self.assertIn("not valid JSON", self.run_main([self.reports])[1])
        os.remove(os.path.join(self.reports, "city_terrain.json"))
        self.write("farms.json", "{}")
        self.assertIn("no report farms.md", self.run_main([self.reports])[1])

    def test_plain_copy_turns_carousels_into_pictures(self):
        report = self.write("city_terrain.md", self.single())
        out = os.path.join(self.tmp.name, "view", "city_terrain.md")
        code, printed = self.run_main(["--plain", report, out])
        self.assertEqual((code, printed.strip()), (0, out))
        with open(out, encoding="utf-8") as f:
            text = f.read()
        self.assertNotIn("carousel", text)
        self.assertNotIn("<!-- slide -->", text)
        self.assertIn("![After — dense](../Make%20Alive/reports/images/city_terrain/after.png)\n\n*After — dense*", text)
        self.assertIn("![Before — 1,230 buildings](../Make%20Alive/reports/images/city_terrain/before.png)", text)
        for src in check.IMAGE.findall(text):
            self.assertTrue(os.path.isfile(os.path.join(os.path.dirname(out), src[1].replace("%20", " "))), src)


if __name__ == "__main__":
    unittest.main()
