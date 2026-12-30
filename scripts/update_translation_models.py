#!/usr/bin/env python3
"""Bring the list of translation models up to date with Mozilla's.

    scripts/update_translation_models.py            # fetch it
    scripts/update_translation_models.py list.json  # from a saved copy

Writes shell/resources/Translation/models.json: the records of Firefox's
translations-models-v2 collection with only the fields merlin-state's
translation.rs reads. Merlin downloads a language's files the first time it is
translated, and checks them against the hashes here. When Mozilla has replaced
a file since, it reads the same collection itself.
"""
import json
import sys
import urllib.request
from pathlib import Path

SOURCE = ('https://firefox.settings.services.mozilla.com/v1/buckets/main/collections/'
          'translations-models-v2/records')
FIELDS = ('fileType', 'version', 'architecture', 'sourceLanguage', 'targetLanguage', 'variant',
          'decompressedHash', 'decompressedSize', 'filter_expression')
OUTPUT = Path(__file__).resolve().parent.parent / 'shell/resources/Translation/models.json'


def trimmed(record):
    kept = {field: record[field] for field in FIELDS if record.get(field)}
    kept['attachment'] = {field: record['attachment'][field] for field in ('location', 'hash', 'size')}
    return kept


def main():
    if len(sys.argv) > 1:
        records = json.loads(Path(sys.argv[1]).read_text())['data']
    else:
        with urllib.request.urlopen(SOURCE, timeout=60) as answer:
            records = json.load(answer)['data']
    # Test versions and what is only for phones are never used.
    records = [record for record in records if 'a' not in record['version']
               and "== 'Android'" not in record.get('filter_expression', '')]
    records.sort(key=lambda r: (r['sourceLanguage'], r['targetLanguage'], r['version'], r['architecture'], r['fileType']))
    lines = ',\n'.join(json.dumps(trimmed(record), separators=(',', ':')) for record in records)
    OUTPUT.write_text(f'{{"data":[\n{lines}\n]}}\n')
    print(f'{len(records)} files in {OUTPUT}')


if __name__ == '__main__':
    main()
