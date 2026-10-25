"""Compile all public examples; generate actual-PDF thumbnails and review sheets."""
import concurrent.futures
import json
import subprocess
import sys
from pathlib import Path
import fitz
ROOT=Path(__file__).resolve().parents[1]
SCRIPTS=ROOT/'skills/latex-resume/scripts'
sys.path.insert(0,str(SCRIPTS))
from templates import catalogue
OUT=ROOT/'output/release-0.6.1'
OUT.mkdir(parents=True,exist_ok=True)
def build(job):
    item,lang=job
    target=OUT/(item['id']+'-'+lang)
    command=[sys.executable,str(SCRIPTS/'build.py'),'--source',str(SCRIPTS.parent/'assets/templates'/f'example-{lang}.md'),'--template',item['id'],'--output',str(target)]
    process=subprocess.run(command,cwd=ROOT,capture_output=True,text=True,timeout=240)
    if process.returncode:
        (OUT/(item['id']+'-'+lang+'-failure.txt')).write_text(process.stdout+process.stderr)
        return {'template':item['id'],'example':lang,'passed':False}
    report=json.loads((target/'verification.json').read_text())
    return {'template':item['id'],'example':lang,'passed':report['passed'],'sha256':report['pdf_sha256'],'pages':report['page_count']}
selected=set(sys.argv[1:])
jobs=[(t,lang) for t in catalogue() if not selected or t['id'] in selected for lang in ('zh','en','styles','quant','quant-zh')]
with concurrent.futures.ThreadPoolExecutor(max_workers=3) as pool:
    previous=OUT/'validation.json'
    results=[r for r in json.loads(previous.read_text()) if r['template'] not in selected] if selected and previous.exists() else []
    for result in pool.map(build,jobs):
        results.append(result);print(json.dumps(result),flush=True)
(OUT/'validation.json').write_text(json.dumps(results,indent=2)+'\n')
if not all(x['passed'] for x in results):sys.exit(1)
for item in catalogue():
    finance = item['id'] in {'investment-banking','quant-research','quant-developer','asset-management','risk-analytics','trading','equity-research','private-equity'}
    for language, example in [('zh','quant-zh' if finance else 'zh'),('en','quant' if finance else 'en')]:
        with fitz.open(OUT/(item['id']+'-'+example)/'resume.pdf') as doc:
            doc[0].get_pixmap(matrix=fitz.Matrix(320/doc[0].rect.width,320/doc[0].rect.width)).save(SCRIPTS.parent/'assets/templates/thumbnails'/item['thumbnails'][language])
# Contact sheets retain text labels and render real PDF pages, 4 designs per page.
for lang in ('quant-zh',):
    doc=fitz.open()
    for i,item in enumerate(catalogue()):
        if i%4==0:page=doc.new_page(width=840,height=1188)
        x=(i%2)*420;y=((i%4)//2)*594
        page.insert_text((x+10,y+16),item['id'],fontsize=12)
        with fitz.open(OUT/(item['id']+'-'+lang)/'resume.pdf') as source:
            page.show_pdf_page(fitz.Rect(x+10,y+25,x+410,y+585),source,0)
    doc.save(OUT/f'gallery-{lang}.pdf')
    for n,page in enumerate(doc):page.get_pixmap(matrix=fitz.Matrix(1.4,1.4)).save(OUT/f'gallery-{lang}-{n+1}.png')
