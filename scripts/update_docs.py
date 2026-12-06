#!/usr/bin/env python3
"""Regenerate the offline HTML progress tracker and guide from their source files."""
import argparse
from datetime import datetime
from html import escape
import json
from pathlib import Path
import re
from urllib.parse import urlsplit
from zoneinfo import ZoneInfo

ROOT = Path(__file__).resolve().parents[1]
DOCS = ROOT / 'docs'
STATUS = ROOT / 'work/project-status.json'
LABELS = {'done': 'Terminé', 'doing': 'En cours', 'todo': 'À faire', 'external': 'À valider sur un autre environnement'}
CSS = '''
:root{color-scheme:light;--bg:#fdf5e6;--ink:#1e293b;--muted:#586170;--line:#d8cebd;--accent:#782343;--code:#f1e7d6;--green:#226041;--amber:#785400}
*{box-sizing:border-box}html{scroll-behavior:smooth;scroll-padding-top:1.5rem}body{margin:0;background:var(--bg);color:var(--ink);font:16px/1.65 system-ui,-apple-system,BlinkMacSystemFont,"Segoe UI",sans-serif}a{color:var(--accent);text-underline-offset:.2em}a:focus-visible,summary:focus-visible{outline:3px solid var(--accent);outline-offset:4px}::selection{background:#e8c6cf;color:#1e293b}.shell{max-width:1120px;margin:auto;padding:0 32px}nav{display:flex;align-items:center;gap:28px;flex-wrap:wrap;padding:22px 0;border-bottom:1px solid var(--line)}nav strong{margin-right:auto;letter-spacing:.03em}nav a{text-decoration:none}nav a[aria-current=page]{font-weight:700;border-bottom:2px solid var(--accent)}header{padding:42px 0 24px}h1{font-size:3rem;line-height:1.15;letter-spacing:-.03em;max-width:900px;margin:0 0 18px}h2{font-size:1.5rem;line-height:1.3;margin:40px 0 16px}h3{font-size:1.1rem;margin:28px 0 10px}p{max-width:78ch;margin:12px 0}header p{font-size:1.1rem;color:var(--muted)}small,.meta{color:var(--muted)}.counts{display:flex;flex-wrap:wrap;gap:10px 28px;padding:18px 0;border-top:1px solid var(--line);border-bottom:1px solid var(--line)}.counts strong{font-variant-numeric:tabular-nums;font-size:1.4rem;margin-right:6px}.step{display:grid;grid-template-columns:220px 1fr;gap:24px;padding:24px 0;border-bottom:1px solid var(--line)}.step h3{margin:0 0 6px;font-size:1.15rem}.step p{margin:6px 0}.state{display:inline-block;font-size:.88rem;font-weight:650;line-height:1.45}.done{color:var(--green)}.doing{color:var(--accent)}.todo{color:var(--muted)}.external{color:var(--amber)}.links{font-size:.87rem;display:flex;flex-wrap:wrap;gap:8px 18px}.history{padding-left:22px}.history li{margin:12px 0}.history time{font-size:.84rem;color:var(--muted);display:block}.guide-layout{display:grid;grid-template-columns:205px minmax(0,1fr);gap:40px}.toc{align-self:start;position:sticky;top:24px;padding-top:20px}.toc a{display:block;font-size:.9rem;line-height:1.45;margin:12px 0;text-decoration:none}.guide h2:first-child{margin-top:20px}.guide p,.guide li{max-width:75ch}.guide li{margin:8px 0}.table-scroll{overflow:auto;margin:20px 0;border-top:1px solid var(--line);border-bottom:1px solid var(--line)}table{width:100%;border-collapse:collapse;font-size:.92rem}th,td{text-align:left;vertical-align:top;padding:12px;border-bottom:1px solid var(--line)}th{background:var(--code);font-weight:650}tr:last-child td{border-bottom:0}code{font: .9em/1.6 ui-monospace,SFMono-Regular,Consolas,monospace;background:var(--code);padding:.13em .3em;border-radius:3px;overflow-wrap:anywhere}pre{background:#0f111a;color:#e2e8f0;padding:20px;overflow:auto;line-height:1.6;border-radius:6px}pre code{padding:0;background:none;color:inherit;white-space:pre;overflow-wrap:normal}.guide ul{padding-left:24px}details{margin:32px 0;border-bottom:1px solid var(--line);padding-bottom:18px}summary{cursor:pointer;font-weight:650}footer{margin-top:48px;padding:24px 0 36px;border-top:1px solid var(--line);font-size:.86rem;color:var(--muted)}.intro-link{display:inline-block;margin-top:8px}.guide-status{padding:14px 0;border-top:1px solid var(--line);border-bottom:1px solid var(--line)}
@media(max-width:760px){.shell{padding:0 20px}header{padding-top:30px}.step{grid-template-columns:1fr;gap:8px}.guide-layout{grid-template-columns:1fr;gap:12px}.toc{position:static;border-bottom:1px solid var(--line);padding:0 0 16px}.toc a{display:inline-block;margin:5px 16px 5px 0}nav{gap:20px}th,td{padding:10px 8px}h1{font-size:2rem}.counts{gap:8px 20px}pre{padding:16px;font-size:.87rem}}
@media(prefers-reduced-motion:reduce){html{scroll-behavior:auto}}@media print{body{background:white;color:black}.shell{max-width:none;padding:0}nav,.toc{display:none}.guide-layout{display:block}pre{white-space:pre-wrap;background:#f2f2f2;color:black}a{color:inherit}.step{break-inside:avoid}footer{margin-top:20px}}
'''


def inline(text, prefix=''):
    parts = re.split(r'(`[^`]+`)', text)
    result = []
    for part in parts:
        if part.startswith('`') and part.endswith('`'):
            result.append('<code>' + escape(part[1:-1]) + '</code>')
            continue
        part = escape(part)
        part = re.sub(r'\*\*(.+?)\*\*', r'<strong>\1</strong>', part)
        def link(match):
            label, target = match.group(1), match.group(2)
            if prefix and not urlsplit(target).scheme and not target.startswith(('/', '#')):
                target = target[len(prefix):] if target.startswith(prefix) else '../' + target
            return f'<a href="{target}">{label}</a>'
        part = re.sub(r'\[([^]]+)\]\(([^)]+)\)', link, part)
        result.append(part)
    return re.sub(r'\*\*(.+?)\*\*', r'<strong>\1</strong>', ''.join(result))


def markdown(source):
    lines = source.splitlines()
    out, toc = [], []
    i = 0
    while i < len(lines):
        line = lines[i]
        if not line.strip() or line.startswith('# '):
            i += 1
            continue
        if line.startswith('```'):
            content = []
            i += 1
            while i < len(lines) and not lines[i].startswith('```'):
                content.append(lines[i]); i += 1
            out.append('<pre><code>' + escape('\n'.join(content)) + '</code></pre>')
            i += 1
        elif line.startswith('## '):
            title = line[3:]
            anchor = 'section-' + str(len(toc) + 1)
            toc.append((anchor, title))
            out.append(f'<h2 id="{anchor}">{escape(title)}</h2>')
            i += 1
        elif line.startswith('|'):
            rows = []
            while i < len(lines) and lines[i].startswith('|'):
                row = [cell.strip() for cell in lines[i].strip().strip('|').split('|')]
                if not all(re.fullmatch(r':?-+:?', cell) for cell in row): rows.append(row)
                i += 1
            header = '<thead><tr>' + ''.join('<th scope="col">'+inline(cell, 'docs/')+'</th>' for cell in rows[0]) + '</tr></thead>'
            body = '<tbody>' + ''.join('<tr>'+''.join('<td>'+inline(cell, 'docs/')+'</td>' for cell in row)+'</tr>' for row in rows[1:]) + '</tbody>'
            out.append('<div class="table-scroll" tabindex="0" role="region" aria-label="Tableau défilant"><table>'+header+body+'</table></div>')
        elif line.startswith('- '):
            items = []
            while i < len(lines) and lines[i].startswith('- '):
                items.append('<li>'+inline(lines[i][2:], 'docs/')+'</li>'); i += 1
            out.append('<ul>'+''.join(items)+'</ul>')
        else:
            paragraph = []
            while i < len(lines) and lines[i].strip() and not lines[i].startswith(('## ', '```', '|', '- ')):
                paragraph.append(lines[i]); i += 1
            out.append('<p>'+inline(' '.join(paragraph), 'docs/')+'</p>')
    return '\n'.join(out), toc


def page(title, current, body, updated):
    nav = ''.join(f'<a href="{name}"'+(' aria-current="page"' if name == current else '')+'>'+label+'</a>' for name,label in [('SUIVI.html','Suivi du projet'),('GUIDE.html','Guide complet')])
    return f'''<!doctype html>
<html lang="fr"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><meta name="color-scheme" content="light"><title>{escape(title)}</title><style>{CSS}</style></head>
<body><div class="shell"><nav aria-label="Documentation Sayf"><strong>SAYF</strong>{nav}</nav>{body}<footer>Documentation locale · mise à jour le {escape(updated)} · <a href="../README.md">README source</a></footer></div></body></html>'''


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--set', nargs=3, action='append', metavar=('ID','STATE','DETAIL'), default=[])
    args = parser.parse_args()
    data = json.loads(STATUS.read_text())
    now = datetime.now(ZoneInfo('Europe/Paris')).isoformat(timespec='seconds')
    by_id = {step['id']: step for step in data['steps']}
    for identifier, state, detail in args.set:
        if identifier not in by_id or state not in LABELS:
            parser.error('Identifiant ou état inconnu : '+identifier+' / '+state)
        step = by_id[identifier]
        step.update(state=state, detail=detail)
        data['history'].insert(0, {'time':now,'title':step['title'],'state':state,'detail':detail})
    data['updated_at'] = now
    STATUS.write_text(json.dumps(data, ensure_ascii=False, indent=2)+'\n')
    human = datetime.fromisoformat(now).strftime('%d/%m/%Y à %H:%M')
    counts = {state:sum(step['state']==state for step in data['steps']) for state in LABELS}
    fallback = (
        f"{counts['todo']} chantiers à faire (hors validations externes)"
        if counts['todo'] > 1
        else (
            '1 chantier à faire (hors validations externes)'
            if counts['todo'] == 1
            else 'Les fonctionnalités prévues sont implémentées.'
        )
    )
    active = next((step['title'] for step in data['steps'] if step['state']=='doing'), fallback)
    stats = '<div class="counts" aria-label="État des étapes">'+''.join(f'<span><strong>{counts[state]}</strong> {label}</span>' for state,label in [('done','terminées'),('doing','en cours'),('todo','à faire'),('external','validations externes')])+'</div>'
    sections = []
    for state, heading in [('doing','En cours'),('todo','À faire'),('done','Terminé'),('external','Validations hors de cette session')]:
        steps = [step for step in data['steps'] if step['state']==state]
        if not steps: continue
        rows = []
        for step in steps:
            links = ''.join(
                f'<a href="{escape(path[len("docs/"):] if path.startswith("docs/") else "../" + path, quote=True)}">{escape(path)}</a>'
                for path in step.get('files', [])
            )
            rows.append(f'<article class="step" id="{step["id"]}"><div><span class="state {state}">{LABELS[state]}</span></div><div><h3>{escape(step["title"])}</h3><p>{escape(step["detail"])}</p><div class="links">{links}</div></div></article>')
        sections.append('<section><h2>'+heading+'</h2>'+''.join(rows)+'</section>')
    history = ''.join('<li><time>'+escape(datetime.fromisoformat(item['time']).strftime('%d/%m à %H:%M'))+'</time><strong>'+escape(item['title'])+'</strong> · '+LABELS[item['state']]+'<br>'+escape(item['detail'])+'</li>' for item in data['history'][:30])
    body = '<header><h1>Suivi du projet Sayf</h1><p>Ce qui fonctionne, ce qui est en cours et ce qui reste à vérifier.</p><p class="meta">Étape actuelle : '+escape(active)+'</p></header>'+'<main>'+stats+''.join(sections)+'</main>'+'<details><summary>Historique des étapes</summary><ol class="history">'+(history or '<li>Suivi initial créé.</li>')+'</ol></details><p>Ce fichier est actualisé à chaque étape terminée. Les vérifications non exécutées sont signalées explicitement.</p>'
    DOCS.mkdir(exist_ok=True)
    (DOCS/'SUIVI.html').write_text(page(data['title'],'SUIVI.html',body,human))
    content, toc = markdown((ROOT/'README.md').read_text())
    architecture = '''<h2 id="architecture">Comment le programme fonctionne</h2><p>Les deux exécutables <code>sf</code> et <code>sayf</code> appellent le même code. Clap analyse les arguments, la configuration active les modules et la détection du système choisit les gestionnaires disponibles.</p><ol><li><strong>Paquets :</strong> le moteur construit un plan de commandes et d’arguments séparés. En simulation, il affiche ce plan. En exécution, il lance les étapes et remonte les erreurs. Le Cockpit présente le plan avant confirmation.</li><li><strong>Fichiers :</strong> la liste lit les métadonnées et, dans un dépôt, les états Git. La lecture enrichie utilise Syntect ; la lecture brute conserve les octets du fichier.</li><li><strong>Recherche :</strong> les bibliothèques <code>ignore</code> et <code>regex</code> parcourent les fichiers selon les exclusions et testent les expressions régulières.</li><li><strong>Système :</strong> <code>sysinfo</code> prélève les compteurs. Les débits réseau sont calculés entre deux relevés. Ratatui présente les données ; Crossterm gère clavier, souris et terminal.</li><li><strong>Cockpit :</strong> une machine à états gère le menu, la saisie, l’attente, les résultats, la confirmation et le moniteur. Les lectures passent par un thread annulable et un canal de résultats ; les aperçus sont bornés.</li></ol><p>Les modules métier résident dans <code>src/modules/</code>, la configuration dans <code>src/config.rs</code>, la détection dans <code>src/os.rs</code>, et l’interface dans <code>src/ui/</code>. Les tests d’intégration se trouvent dans <code>tests/cli.rs</code> et le parcours de terminal dans <code>scripts/terminal_smoke.py</code>.</p><h2 id="maintenance">Mettre à jour cette documentation</h2><p>Le suivi provient de <code>work/project-status.json</code>. Le guide reprend le README et l’explication de l’architecture. Le script régénère les deux fichiers, avec leur date de mise à jour.</p><pre><code>python3 scripts/update_docs.py
python3 scripts/update_docs.py --set identifiant done "Résultat vérifié de l’étape"</code></pre><p>États disponibles : <code>done</code> (terminé), <code>doing</code> (en cours), <code>todo</code> (à faire), <code>external</code> (validation nécessitant un autre environnement). Utiliser un identifiant présent dans le fichier JSON.</p>'''
    toc += [('architecture','Fonctionnement interne'),('maintenance','Mise à jour des fichiers')]
    navigation='<aside class="toc" aria-label="Sommaire">'+''.join(f'<a href="#{anchor}">{escape(label)}</a>' for anchor,label in toc)+'</aside>'
    body='<header><h1>Utiliser et comprendre Sayf</h1><p>Installation, commandes, Cockpit, configuration et fonctionnement interne.</p><a class="intro-link" href="SUIVI.html">Voir l’état réel du projet et les validations restantes</a></header><main class="guide-layout">'+navigation+'<article class="guide">'+content+architecture+'</article></main>'
    (DOCS/'GUIDE.html').write_text(page('Sayf · guide complet','GUIDE.html',body,human))
    print('docs/SUIVI.html et docs/GUIDE.html mis à jour le '+human)


if __name__ == '__main__':
    main()
