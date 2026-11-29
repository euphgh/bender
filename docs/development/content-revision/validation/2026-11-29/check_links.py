from pathlib import Path
from html.parser import HTMLParser
from urllib.parse import urlsplit,unquote
import json,re,sys
root=Path(sys.argv[1] if len(sys.argv)>1 else 'target/documentation-book').resolve()
class Page(HTMLParser):
 def __init__(self): super().__init__();self.ids=set();self.links=[]
 def handle_starttag(self,tag,attrs):
  a=dict(attrs)
  if 'id' in a:self.ids.add(a['id'])
  if tag=='a' and 'name' in a:self.ids.add(a['name'])
  for key in ('href','src'):
   if key in a:self.links.append(a[key])
pages={}
for p in root.rglob('*.html'):
 obj=Page();obj.feed(p.read_text());pages[p]=obj
errors=[];count=0
for p,obj in pages.items():
 for link in obj.links:
  u=urlsplit(link)
  if u.scheme or u.netloc or not link:continue
  count+=1;dest=((root/unquote(u.path).lstrip('/')) if u.path.startswith('/') else (p.parent/unquote(u.path))).resolve() if u.path else p
  if dest.is_dir():dest=dest/'index.html'
  if not dest.exists():errors.append(f'{p.relative_to(root)}: missing {link}')
  elif u.fragment and dest in pages and unquote(u.fragment) not in pages[dest].ids:errors.append(f'{p.relative_to(root)}: missing anchor {link}')
# Markdown local destinations in source, excluding fenced examples.
mdlinks=0
for p in Path('book/src').rglob('*.md'):
 text=re.sub(r'```.*?```','',p.read_text(),flags=re.S)
 for link in re.findall(r'\]\(([^)\s]+)\)',text):
  u=urlsplit(link)
  if u.scheme or u.netloc:continue
  mdlinks+=1;dest=((root/unquote(u.path).lstrip('/')) if u.path.startswith('/') else (p.parent/unquote(u.path))).resolve() if u.path else p.resolve()
  if not dest.exists():errors.append(f'{p}: missing Markdown {link}')
result=dict(html_pages=len(pages),html_local_links=count,markdown_local_links=mdlinks,errors=sorted(set(errors)))
Path(sys.argv[2] if len(sys.argv)>2 else 'target/documentation-validation/links.json').write_text(json.dumps(result,indent=2));print(json.dumps(result,indent=2));raise SystemExit(bool(errors))
