import { Link } from 'react-router-dom';
import { SiteFrame } from '@/components/layout/SiteFrame';
import { Ladder } from '@/components/marketing/Ladder';

export function NotFoundPage() {
  return <SiteFrame>
    <main id="main" className="band missing">
      <div>
        <h1>There is no page here</h1>
        <p>The server answered, so this one is not a connection problem. The address may be mistyped, or the page has moved.</p>
        <p><Link to="/docs">Look through the documentation</Link> or <Link to="/">go to the home page</Link>.</p>
      </div>
      <Ladder name="missing" />
    </main>
  </SiteFrame>;
}
