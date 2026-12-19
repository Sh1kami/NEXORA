"""Convert a supplied Protocol-Data ZIP into the NEXORA offline rule catalog."""
import argparse
import hashlib
import json
import re
import zipfile
from pathlib import Path

SERVERS = ('Atlanta', 'Boston', 'Chicago', 'Dallas', 'Denver', 'Detroit', 'Houston',
           'Las Vegas', 'Los Angeles', 'Memphis', 'Miami', 'New York', 'Orlando',
           'Phoenix', 'Portland', 'San Diego', 'San Francisco', 'Seattle', 'Washington')
FORUM = 'https://forum.majestic-rp.ru/'


def clean(value):
    return re.sub(r'\s+', ' ', str(value or '')).strip()


def convert(archive):
    with zipfile.ZipFile(archive) as source:
        names = source.namelist()
        if sum(entry.file_size for entry in source.infolist()) > 64_000_000:
            raise ValueError('Rule archive exceeds the expected uncompressed size')
        manifest_name = next(name for name in names if name.endswith('/data/manifest.json'))
        prefix = manifest_name.removesuffix('manifest.json')
        manifest = json.loads(source.read(manifest_name))
        packs = []
        for server in ('', *SERVERS):
            key = server.lower().replace(' ', '') or 'rules'
            raw = source.read(prefix + key + '.json')
            if hashlib.sha256(raw).hexdigest()[:16] != manifest['servers'][key]['sha']:
                raise ValueError(f'Checksum mismatch: {key}')
            data = json.loads(raw)
            documents, seen, sections = [], set(), set()
            for doc_id, doc in sorted(data.items()):
                title = clean(doc.get('title')) or doc_id
                short = clean(doc.get('short')) or doc_id
                for part in doc.get('parts', []):
                    for chapter in part.get('chapters', []):
                        for article in chapter.get('articles', []):
                            number = clean(article.get('num')).rstrip('.')
                            article_title = clean(article.get('title'))
                            body = '\n'.join(f"{clean(item.get('n'))} {clean(item.get('t'))}".strip()
                                             for item in article.get('parts', []) if clean(item.get('t')))
                            text = '\n\n'.join(item for item in (article_title, body) if item)
                            if not text or len(text.encode('utf-8')) > 96_000:
                                continue
                            identity = (title.casefold(), number, clean(text).casefold())
                            if identity in seen:
                                continue
                            seen.add(identity)
                            section = f'{short} · {number or article_title[:40]}'
                            if section in sections:
                                chapter_title = clean(chapter.get('title'))[:28]
                                section = f'{short} · {chapter_title} · {number or article_title[:25]}'
                            serial = 2
                            original = section
                            while section in sections:
                                section = f'{original} · {serial}'
                                serial += 1
                            if len(section.encode('utf-8')) > 120:
                                section = f'{doc_id[:20]} · {len(documents)+1} · {number}'
                            sections.add(section)
                            documents.append({'server': server, 'title': title[:150], 'section': section,
                                              'source': FORUM, 'text': text})
            packs.append({'server': server, 'date': manifest['servers'][key]['date'],
                          'sha': manifest['servers'][key]['sha'], 'documents': documents})
        return {'updated': manifest['updated'], 'packs': packs}


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('archive', type=Path)
    parser.add_argument('output', type=Path)
    args = parser.parse_args()
    result = convert(args.archive)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(result, ensure_ascii=False, separators=(',', ':')), encoding='utf-8')
    for pack in result['packs']:
        print(f"{pack['server'] or 'OOC'}: {len(pack['documents'])} articles ({pack['date']})")
    print('Total:', sum(len(pack['documents']) for pack in result['packs']))
