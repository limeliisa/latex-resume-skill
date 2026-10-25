"""Rebuild the 15 project-authored layouts from their reviewed design definitions."""
import json
import re
from pathlib import Path
ROOT = Path(__file__).resolve().parents[1]
ASSETS = ROOT / 'skills/latex-resume/assets/templates'
DESIGNS = [
# id, label, category, family, alignment, heading, entry, margin, top, name, before, after, color
('investment-banking','投行经典','金融 / 量化','serif','center','rule','stacked',15,12,23,8,4,'161616'),
('quant-research','量化研究','金融 / 量化','serif','left','double','inline',13,12,25,9,4,'172D46'),
('quant-developer','量化开发','金融 / 量化','sans','left','accent','stacked',14,12,24,8,4,'183E59'),
('asset-management','资产管理','金融 / 量化','serif','center','plain','ruled',18,14,25,10,5,'253A30'),
('risk-analytics','风险分析','金融 / 量化','sans','left','rule','inline',16,13,22,8,4,'292929'),
('trading','交易策略','金融 / 量化','sans','right','double','stacked',12,11,23,7,3,'1B3348'),
('equity-research','证券研究','金融 / 量化','serif','left','band','stacked',16,14,24,10,4,'25384B'),
('private-equity','私募投资','金融 / 量化','serif','center','double','stacked',17,13,24,9,4,'302B25'),
('academic','学术履历','学术 / 研究','serif','left','plain','stacked',18,15,26,12,5,'262626'),
('research-engineer','研究工程','学术 / 研究','sans','left','accent','inline',15,13,24,10,4,'244C49'),
('graduate','应届毕业生','通用 / 工程','sans','center','band','stacked',14,12,24,9,4,'24516B'),
('executive','资深管理','通用 / 工程','serif','left','rule','ruled',18,15,28,11,5,'252525'),
('consulting','咨询顾问','通用 / 工程','sans','center','double','inline',16,12,24,8,4,'273247'),
('engineering','工程技术','通用 / 工程','sans','left','plain','inline',12,12,23,8,4,'252525'),
('editorial','编辑出版','通用 / 工程','serif','right','accent','stacked',17,14,27,10,5,'623C36'),
]
items=[]
base=(ASSETS/'minimal.tex').read_text()
for id,name,category,family,align,section,entry,margin,top,size,before,after,color in DESIGNS:
    tex=base
    if id in {'trading','engineering'}:
        tex=tex.replace('topsep=0pt,itemsep=',r'before=\raggedright,topsep=0pt,itemsep=')
    tex='% Project-authored design; shared macros retain sb2nov/resume and resume-chinese MIT notices.\n'+tex
    tex=re.sub(r'\\geometry\{[^}]+\}',lambda m:rf'\geometry{{left={margin}mm,right={margin}mm,top={top}mm,bottom={top}mm,noheadfoot}}',tex)
    tex=tex.replace(r'\fontsize{22}{27}',rf'\fontsize{{{size}}}{{{size+5}}}')
    alignment={'center':r'\centering','left':r'\raggedright','right':r'\raggedleft'}[align]
    tex=tex.replace(r'\centering',alignment)
    for key in ('stronggray','linkblue'):
        tex=re.sub(r'\\definecolor\{'+key+r'\}\{HTML\}\{[^}]+\}',lambda m:rf'\definecolor{{{key}}}{{HTML}}{{{color}}}',tex)
    if family=='serif':
        tex=tex.replace(r'\setmainfont[Path=fonts/,Ligatures=NoCommon,Mapping=,BoldFont=NotoSansSC-Bold.ttf]{NotoSansSC-Regular.ttf}',r'\setmainfont[Path=fonts/,Ligatures=NoCommon,Mapping=,BoldFont=texgyretermes-bold.otf]{texgyretermes-regular.otf}')
    heading=r'\titleformat{\section}{\fontsize{12}{16}\selectfont\bfseries\color{stronggray}}{}{0em}{}'
    if section=='rule': heading+=r'[{\color{stronggray}\titlerule[0.5pt]}]'
    elif section=='double': heading+=r'[{\color{stronggray}\titlerule[0.8pt]\vspace{1.4pt}\titlerule[0.3pt]}]'
    elif section=='band':
        heading=r'\newcommand{\sectionband}[1]{\colorbox{stronggray!9}{\parbox{\dimexpr\linewidth-2\fboxsep\relax}{\strut #1}}}'+'\n'+heading[:-2]+r'{\sectionband}'
    elif section=='accent': heading=heading[:-2]+r'{\color{stronggray}\vrule width 2pt\hspace{6pt}}'
    tex=re.sub(r'\\titleformat\{\\section\}[^\n]+',lambda m:heading,tex)
    tex=re.sub(r'\\titlespacing\*[^\n]+',lambda m:rf'\titlespacing*{{\section}}{{0pt}}{{{before}pt}}{{{after}pt}}',tex)
    if entry=='inline':
        macro=r'\newcommand{\entry}[3]{\par\vspace{4pt}\noindent\textbf{#1}\enspace #2\hfill #3\par\nopagebreak}'
    elif entry=='ruled':
        macro=r'\newcommand{\entry}[3]{\par\vspace{5pt}\noindent\textbf{#1}\par #2\hfill #3\par\nopagebreak\vspace{1pt}{\color{stronggray!25}\hrule height 0.2pt}\vspace{2pt}}'
    else: macro=r'\newcommand{\entry}[3]{\par\vspace{4pt}\noindent\textbf{#1}\par #2\hfill #3\par\nopagebreak}'
    tex=re.sub(r'\\newcommand\{\\entry\}[^\n]+',lambda m:macro,tex)
    (ASSETS/(id+'.tex')).write_text(tex)
    items.append(dict(id=id,name=name,category=category,description={'serif':'衬线英文 / 中文黑体','sans':'中英文无衬线'}[family]+' · '+{'center':'居中页眉','left':'左对齐页眉','right':'右对齐页眉'}[align]+' · '+{'rule':'细线栏目','double':'双线栏目','plain':'纯文字栏目','band':'浅底栏目','accent':'竖线栏目'}[section],filename=id+'.tex',source='',license='MIT',license_files=['LICENSE.txt','LICENSE.sb2nov.txt'],font_family=family,header_align=align,section_style=section,entry_style=entry))
(ASSETS/'collection.json').write_text(json.dumps(items,ensure_ascii=False,indent=2)+'\n')
