"""Cross-check exact identifiers using local snapshots of the four publishers' indexes."""
from pathlib import Path
import argparse
import json
import lzma
import re
import sqlite3

def audit(root, indexes):
    with sqlite3.connect(indexes.winget.resolve().as_uri()+'?mode=ro', uri=True) as db:
        winget = {row[0] for row in db.execute('select id from ids')}
    brew = {e['token'] for e in json.loads(indexes.casks.read_text())}
    brew.update('+'+e['name'] for e in json.loads(indexes.formulas.read_text()))
    flathub = set(json.loads(indexes.flathub.read_text()))
    with lzma.open(indexes.debian, 'rt') as f:
        debian = {line[9:].strip() for line in f if line.startswith('Package: ')}
    registries = {5:winget, 6:brew, 7:flathub, 9:debian}
    names = set()
    counts = dict.fromkeys(registries, 0)
    for line in (root/'src/modules/apps.txt').read_text().splitlines():
        if line.startswith('#'):
            continue
        row = line.split('|')
        if len(row) != 10 or row[0] in names or not re.fullmatch('[a-z0-9][a-z0-9-]*',row[0]):
            raise ValueError(f'Invalid record: {row[0]}')
        names.add(row[0])
        for column, registry in registries.items():
            value = row[column]
            if value:
                if value not in registry:
                    raise ValueError(f'Unknown ID in {row[0]} column {column}: {value}')
                counts[column] += 1
    print(len(names), 'apps · WinGet / Homebrew / Flathub / Debian', list(counts.values()))

if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ['winget', 'casks', 'formulas', 'flathub', 'debian']:
        parser.add_argument(key, type=Path)
    audit(Path(__file__).resolve().parents[1], parser.parse_args())
