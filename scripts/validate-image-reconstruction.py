"""Rebuild the fictional image reconstruction and its flowing-text edit."""
import argparse
import json
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
SKILL = ROOT / 'skills/latex-resume'
sys.path.insert(0, str(SKILL / 'scripts'))
from build import select_engine
import fitz


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', type=Path, default=ROOT / 'output/image-reconstruction-validation')
    args = parser.parse_args()
    engine = select_engine('tectonic')[1]
    if not engine:
        parser.error('Run skills/latex-resume/scripts/setup.py first (Tectonic required).')
    source = ROOT / 'examples/image-reconstruction'
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=False)
    reports = []
    for variant in ('original', 'edited'):
        project = output / variant
        project.mkdir()
        for filename in ('main.tex', 'content.tex', 'expected-text.txt'):
            origin = source / filename
            if variant == 'edited' and filename != 'main.tex':
                origin = source / 'edit-test' / filename
            shutil.copyfile(origin, project / filename)
        shutil.copytree(SKILL / 'assets/fonts', project / 'fonts')
        build = project / 'build'
        build.mkdir()
        with (build / 'build.log').open('w', encoding='utf-8') as log:
            subprocess.run([str(engine), '--untrusted', '--keep-logs', '--bundle',
                'https://data1b.fullyjustified.net/tlextras-2022.0r0.tar',
                '--outdir', str(build), 'main.tex'], cwd=project,
                stdout=log, stderr=subprocess.STDOUT, check=True)
        subprocess.run([sys.executable, str(SKILL / 'scripts/verify.py'),
            '--pdf', str(build / 'main.pdf'), '--expected', str(project / 'expected-text.txt'),
            '--log', str(build / 'main.log'), '--pages', '1',
            '--report', str(build / 'verification.json'), '--render', str(build / 'preview')], check=True)
        with fitz.open(build / 'main.pdf') as pdf:
            if any(page.get_images() for page in pdf):
                raise ValueError('Reconstructed text must not be flattened into raster images')
        report = json.loads((build / 'verification.json').read_text())
        reports.append({'variant': variant, 'passed': report['passed'],
                        'pdf_sha256': report['pdf_sha256'], 'embedded_raster_images': 0})
    (output / 'validation.json').write_text(json.dumps(reports, indent=2) + '\n')


if __name__ == '__main__':
    main()
