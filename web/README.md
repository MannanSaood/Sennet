# Sennet website

One Vite and React project, with two parts:

- **The public site**: home, `/platform` and `/docs`. The build writes each page out as HTML, so it can be read without JavaScript.
- **The workspace** of the optional platform: `/login`, `/register` and `/dashboard`. It runs in the browser and stays out of search engines.

| Command | What it does |
|---|---|
| `npm run dev` | Runs it locally, without pre-rendering |
| `npm run build` | Builds it, writes every public page as HTML, and checks each page's text, title, canonical address and links |
| `npm run preview` | Serves the build at `127.0.0.1:4173` with the same routes as Vercel |
| `npm run test:browser` | Runs the browser tests against the build, so build first. Set `BROWSER_CHANNEL=chrome` to use the Chrome you already have |

To add or change things:

- **A docs page:** add the Markdown file to `src/content/docs/` and an entry to `navigation.ts` beside it. The sitemap follows.
- **Example output:** never type it. Write `{{lab:name}}` in the Markdown to include `src/content/lab/name.txt`, which `tests/capture_lab_output.py` records from real failures.
- **A workspace route:** add it to `vercel.json` and `deploy/nginx.conf` too, or opening it directly returns 404.
- **The look of the public site:** it is all in `src/site.css`. Red marks whatever ended a connection, and nothing else.
