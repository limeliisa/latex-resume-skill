import sys
import json
import subprocess
import tempfile
from pathlib import Path
import unittest

SCRIPTS = Path(__file__).resolve().parents[1] / 'skills/latex-resume/scripts'
sys.path.insert(0, str(SCRIPTS))
from templates import catalogue, get_template, column_split
from build import convert


class TemplateTests(unittest.TestCase):
    def test_catalogue_whitelist_and_copy(self):
        self.assertEqual(len(catalogue()), 20)
        self.assertEqual(len({t['id'] for t in catalogue()}), 20)
        for value in ['../resume.tex', '/tmp/a.tex', '', None, True, ['classic']]:
            with self.assertRaises(ValueError):
                get_template(value)
        items = catalogue()
        items[0]['filename'] = '/tmp/evil'
        self.assertEqual(get_template()['filename'], 'resume.tex')
        items[-1]['license_files'].clear()
        self.assertEqual(get_template('modern')['license_files'], ['LICENSE.txt', 'LICENSE.sb2nov.txt'])

    def test_every_layout_preserves_identical_content_and_font_size(self):
        source = '# Example 示例\nContact 联系\n## Experience 经历\n### Company 公司 | Role 工程师 | 2026\n- **Bold 加粗** and 100% _ # &\n## Skills 技能\nPython and 中文'
        expected = convert(source)[1]
        layouts = []
        for item in catalogue():
            tex, text = convert(source, 11, item['id'])
            self.assertEqual(text, expected)
            self.assertIn(r'\fontsize{11}{', tex)
            self.assertIn(r'\textbf{Bold 加粗}', tex)
            self.assertNotIn('%%BODY%%', tex)
            self.assertTrue((SCRIPTS.parent / 'assets/templates' / item['filename']).is_file())
            layouts.append(tex)
        self.assertEqual(len(set(layouts)), 20)
        tex, _ = convert('# Name\ncontact only', template_id='two-column')
        self.assertNotIn(r'\begin{multicols}', tex)
        tex, _ = convert(source, template_id='two-column')
        self.assertEqual(tex.count(r'\begin{multicols}{2}'), 1)
        self.assertEqual(tex.count(r'\end{multicols}'), 1)
        tex, _ = convert('# Name\n## Experience\n- Short content', template_id='two-column')
        self.assertNotIn(r'\begin{multicols', tex)

    def test_browser_metrics_are_read_from_tex_and_independent(self):
        classic, minimal, columns = catalogue()[:3]
        self.assertEqual(classic['layout']['margins']['left'], 7)
        self.assertEqual(minimal['layout']['name_size'], 22)
        self.assertEqual(columns['layout']['columns'], 2)
        classic['layout']['margins']['left'] = 999
        self.assertEqual(get_template()['layout']['margins']['left'], 7)

    def test_new_layouts_have_distinct_structure_and_assets(self):
        compact, modern = get_template('compact'), get_template('modern')
        self.assertEqual(compact['layout']['section_style'], 'plain')
        self.assertEqual(modern['layout']['header_align'], 'left')
        self.assertEqual(modern['layout']['section_style'], 'band')
        for item in catalogue():
            for name in item['license_files']:
                self.assertTrue((SCRIPTS.parent / 'assets/templates' / name).is_file())
            self.assertEqual(set(item['thumbnails']), {'zh', 'en'})
            self.assertEqual(item['thumbnail'], item['thumbnails']['zh'])
            for language, filename in item['thumbnails'].items():
                asset = SCRIPTS.parent / 'assets/templates/thumbnails' / filename
                self.assertTrue(asset.is_file(), f"{item['id']} {language}")
                self.assertEqual(asset.read_bytes()[:8], b'\x89PNG\r\n\x1a\n')

    def test_fractional_size_avatar_compiles_without_font_substitutions(self):
        # Centered minipages initialize CM math struts at the current body size.
        # Default 10.5pt used to compile with 10.95pt substitutes and fail verify.
        from build import select_engine
        if not select_engine('auto')[1]:
            self.skipTest('Install the project compiler with setup.py')
        if not (SCRIPTS.parent / 'assets/fonts/NotoSansSC-Regular.ttf').is_file():
            self.skipTest('Install project fonts with setup.py')
        import fitz
        with tempfile.TemporaryDirectory() as directory:
            folder = Path(directory)
            source = folder / 'example.md'
            source.write_text('# Fictional Example 示例\nexample@example.com\n## Experience 经历\n- Fictional demonstration. 虚构示例。', encoding='utf-8')
            avatar = folder / 'avatar.pdf'
            doc = fitz.open()
            page = doc.new_page(width=120, height=150)
            page.draw_rect(page.rect, fill=(0.2, 0.5, 0.7))
            doc.save(avatar)
            doc.close()
            for item in catalogue():
                with self.subTest(template=item['id']):
                    output = folder / item['id']
                    result = subprocess.run([sys.executable, str(SCRIPTS / 'build.py'),
                        '--source', str(source), '--avatar', str(avatar),
                        '--template', item['id'], '--font-size', '10.5',
                        '--output', str(output)], capture_output=True, text=True, timeout=180)
                    self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
                    report = json.loads((output / 'verification.json').read_text())
                    self.assertTrue(report['passed'])
                    self.assertEqual(report['font_and_overflow_warnings'], [])
                    self.assertTrue(report['exact_text_match'])
                    with fitz.open(output / 'resume.pdf') as pdf:
                        self.assertEqual(len(pdf), 1)
                        # PDF avatar is embedded as a form, and must remain present.
                        self.assertTrue(pdf[0].get_xobjects())

    def test_section_split_ignores_font_bold_and_logo_markup(self):
        self.assertEqual(column_split([10, 80, 50, 20]), 2)
        self.assertEqual(column_split([10, 10, 10]), 1)
        self.assertIsNone(column_split([10]))
        plain = '# Name\n## One\n' + 'a'*20 + '\n## Two\n' + 'b'*50 + '\n## Three\n' + 'c'*30
        formatted = plain.replace('a'*20, '<size:24>**'+'a'*20+'**</size> ![logo:bupt@48]')
        before = convert(plain, template_id='two-column')[0].split(r'\columnbreak')[1]
        after = convert(formatted, template_id='two-column')[0].split(r'\columnbreak')[1]
        self.assertEqual(before, after)
