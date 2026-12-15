import { useEffect, useMemo, useState } from 'react';
import {
  ArrowRight,
  Check,
  CircleUserRound,
  CreditCard,
  Menu,
  Minus,
  Package,
  Plus,
  Search,
  Settings,
  ShoppingBag,
  Store,
  X,
} from 'lucide-react';

type Product = {
  id: string;
  name: string;
  description: string;
  price: number;
  category: string;
  image: string;
  featured?: boolean;
};
const initialProducts: Product[] = [
  {
    id: 'tw-001',
    name: 'Twilight Premium',
    description: 'A premium membership with exclusive server perks.',
    price: 249,
    category: 'Ranks',
    image:
      'https://images.unsplash.com/photo-1519608487953-e999c86e7455?auto=format&fit=crop&w=900&q=85',
    featured: true,
  },
  {
    id: 'tw-002',
    name: 'Celestial Rank',
    description: 'Stand out with additional privileges and cosmetics.',
    price: 499,
    category: 'Ranks',
    image:
      'https://images.unsplash.com/photo-1462331940025-496dfbfc7564?auto=format&fit=crop&w=900&q=85',
  },
  {
    id: 'tw-003',
    name: '2,500 Credits',
    description: 'A balance top-up for the in-game store.',
    price: 99,
    category: 'Currency',
    image:
      'https://images.unsplash.com/photo-1534796636912-3b95b3ab5986?auto=format&fit=crop&w=900&q=85',
  },
  {
    id: 'tw-004',
    name: 'Mystery Crate',
    description: 'A curated collection of rare in-game rewards.',
    price: 149,
    category: 'Items',
    image:
      'https://images.unsplash.com/photo-1518709268805-4e9042af9f23?auto=format&fit=crop&w=900&q=85',
  },
];
const money = (n: number) =>
  new Intl.NumberFormat('en-PH', {
    style: 'currency',
    currency: 'PHP',
    maximumFractionDigits: 2,
  }).format(n);
type CartLine = { product: Product; quantity: number };
const API_URL = (import.meta.env.VITE_API_URL || (import.meta.env.DEV ? 'http://localhost:8080' : window.location.origin)).replace(/\\/$/, '');
const productImage = (category: string) =>
  category === 'Ranks'
    ? 'https://images.unsplash.com/photo-1519608487953-e999c86e7455?auto=format&fit=crop&w=900&q=85'
    : category === 'Currency'
      ? 'https://images.unsplash.com/photo-1534796636912-3b95b3ab5986?auto=format&fit=crop&w=900&q=85'
      : 'https://images.unsplash.com/photo-1518709268805-4e9042af9f23?auto=format&fit=crop&w=900&q=85';

export default function App() {
  const [products, setProducts] = useState(initialProducts);
  const [cart, setCart] = useState<CartLine[]>([]);
  const [page, setPage] = useState<'store' | 'admin'>(window.location.pathname.split(String.fromCharCode(47)).filter(Boolean).slice(-2).join('-') === 'secret-admin' ? 'admin' : 'store');
  const [category, setCategory] = useState('All');
  const [query, setQuery] = useState('');
  const [cartOpen, setCartOpen] = useState(false);
  const [checkoutOpen, setCheckoutOpen] = useState(false);
  const [mobileOpen, setMobileOpen] = useState(false);
  const [notice, setNotice] = useState('');
  const [newName, setNewName] = useState('');
  const [newPrice, setNewPrice] = useState('99');
  const [adminUsername, setAdminUsername] = useState('');
  const [adminPassword, setAdminPassword] = useState('');
  const [adminAuthenticated, setAdminAuthenticated] = useState(false);
  const [adminChecking, setAdminChecking] = useState(true);
  const [newDescription, setNewDescription] = useState('');
  const [newCategory, setNewCategory] = useState('Items');
  const [savingProduct, setSavingProduct] = useState(false);
  const [playerName, setPlayerName] = useState('');
  const [checkingOut, setCheckingOut] = useState(false);
  const [apiAvailable, setApiAvailable] = useState(false);
  useEffect(() => {
    if (page !== 'admin') { setAdminChecking(false); return; }
    if (!API_URL) { setAdminChecking(false); return; }
    fetch(`${API_URL}/api/admin/session`, { credentials: 'include' })
      .then(response => { if (!response.ok) throw new Error('Login required'); setAdminAuthenticated(true); })
      .catch(() => setAdminAuthenticated(false))
      .finally(() => setAdminChecking(false));
  }, [page]);
  useEffect(() => {
    if (!API_URL) return;
    fetch(`${API_URL}/api/products`)
      .then(r => {
        if (!r.ok) throw new Error('API unavailable');
        return r.json();
      })
      .then(
        (
          rows: Array<{
            id: string;
            name: string;
            description: string;
            price: number;
            category: string;
          }>
        ) => {
          if (rows.length) {
            setProducts(
              rows.map(p => ({ ...p, image: productImage(p.category) }))
            );
            setApiAvailable(true);
          }
        }
      )
      .catch(() => setApiAvailable(false));
  }, []);
  useEffect(() => {
    const params = new URLSearchParams(window.location.search);
    const orderId = params.get('order');
    if (params.get('paypal') === 'return' && orderId) {
      fetch(`${API_URL}/api/checkout/paypal/capture`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ order_id: orderId }),
      })
        .then(async r => {
          const data = await r.json();
          if (!r.ok) throw new Error(data.error || 'PayPal capture failed');
          setCart([]);
          setNotice('Payment confirmed. Your order is being delivered.');
        })
        .catch(error =>
          setNotice(
            error instanceof Error ? error.message : 'PayPal capture failed'
          )
        )
        .finally(() =>
          window.history.replaceState({}, '', window.location.pathname)
        );
    } else if (params.get('checkout') === 'return') {
      setNotice(
        'Payment submitted. Waiting for verified PayMongo confirmation.'
      );
      window.history.replaceState({}, '', window.location.pathname);
    }
  }, []);
  const categories = [
    'All',
    ...Array.from(new Set(products.map(p => p.category))),
  ];
  const filtered = useMemo(
    () =>
      products.filter(
        p =>
          (category === 'All' || p.category === category) &&
          (p.name + ' ' + p.description)
            .toLowerCase()
            .includes(query.toLowerCase())
      ),    [products, category, query]  );
  const count = cart.reduce((n, l) => n + l.quantity, 0);
  const total = cart.reduce((n, l) => n + l.product.price * l.quantity, 0);
  function add(product: Product) {
    setCart(lines => {
      const found = lines.find(l => l.product.id === product.id);
      return found
        ? lines.map(l =>
            l.product.id === product.id ? { ...l, quantity: l.quantity + 1 } : l
          )
        : [...lines, { product, quantity: 1 }];
    });    setNotice('Added to your bag');
    window.setTimeout(() => setNotice(''), 1800);
  }
  function change(id: string, delta: number) {
    setCart(lines =>
      lines
        .map(l =>
          l.product.id === id ? { ...l, quantity: l.quantity + delta } : l
        )
        .filter(l => l.quantity > 0)
    );
  }
  async function startCheckout(method: string) {
    if (!cart.length) return;
    if (!/^[A-Za-z0-9_]{3,16}$/.test(playerName.trim())) {
      setNotice('Enter a valid Minecraft username (3-16 characters).');
      return;
    }
    setCheckingOut(true);
    try {
      const response = await fetch(`${API_URL}/api/checkout`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          payment_method: method,
          player_name: playerName.trim(),
          items: cart.map(line => ({
            product_id: line.product.id,
            quantity: line.quantity,
          })),
        }),
      });
      const data = await response.json();
      if (!response.ok)
        throw new Error(data.error || 'Checkout could not be started');
      window.location.assign(data.checkout_url);
    } catch (error) {
      setNotice(error instanceof Error ? error.message : 'Checkout failed');
    } finally {
      setCheckingOut(false);
    }
  }
  async function adminLogin(event: { preventDefault: () => void }) {
    event.preventDefault();
    if (!API_URL) { setNotice('Admin API is not connected to this preview.'); return; }
    setAdminChecking(true);
    try {
      const response = await fetch(`${API_URL}/api/admin/login`, {
        method: 'POST', credentials: 'include',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ username: adminUsername.trim(), password: adminPassword }),
      });
      const data = await response.json();
      if (!response.ok) throw new Error(data.error || 'Login failed');
      setAdminAuthenticated(true); setAdminPassword('');
      setNotice('Admin session started.');
    } catch (error) {
      setNotice(error instanceof Error ? error.message : 'Login failed');
    } finally { setAdminChecking(false); }
  }
  async function adminLogout() {
    if (API_URL) await fetch(`${API_URL}/api/admin/logout`, { method: 'POST', credentials: 'include' }).catch(() => {});
    setAdminAuthenticated(false);
    window.location.assign('.');
  }
  async function addProduct(event: { preventDefault: () => void }) {
    event.preventDefault();
    if (!newName.trim() || !newDescription.trim() || !newCategory.trim() || !Number.isFinite(Number(newPrice)) || Number(newPrice) <= 0) {
      setNotice('Complete all product fields with a valid price.'); return;
    }
    if (!API_URL) { setNotice('Admin API is not connected to this preview.'); return; }
    setSavingProduct(true);
    try {
      const response = await fetch(`${API_URL}/api/admin/products`, {
        method: 'POST', credentials: 'include',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ name: newName.trim(), description: newDescription.trim(), price: Number(newPrice), category: newCategory.trim() }),
      });
      const data = await response.json();
      if (!response.ok) throw new Error(data.error || 'Could not save product');
      setProducts(items => [...items, { ...data, image: productImage(data.category) }]);
      setNewName(''); setNewDescription(''); setNewPrice('99'); setNewCategory('Items');
      setNotice('Product saved to the store.');
    } catch (error) {
      setNotice(error instanceof Error ? error.message : 'Product save failed');
    } finally { setSavingProduct(false); }
  }
  async function deleteProduct(id: string) {
    try {
      const response = await fetch(
        `${API_URL}/api/admin/products/${encodeURIComponent(id)}`,
        { method: 'DELETE', credentials: 'include' }
      );
      const data = await response.json();
      if (!response.ok)
        throw new Error(data.error || 'Could not remove product');
      setProducts(items => items.filter(p => p.id !== id));
      setNotice('Product removed from the storefront.');
    } catch (error) {
      setNotice(
        error instanceof Error ? error.message : 'Product removal failed'
      );
    }
  }
  return (
    <div className="app-shell">
      <header className="topbar">
        <button
          className="icon-btn mobile-menu"
          onClick={() => setMobileOpen(!mobileOpen)}
          aria-label="Toggle menu"
        >
          <Menu size={19} />
        </button>
        <button className="brand" onClick={() => setPage('store')}>
          <Store size={24} />
          <span>
            TWILIGHT<span className="brand-sub">OFFICIAL STORE</span>
          </span>
        </button>
        <nav className={mobileOpen ? 'nav nav-open' : 'nav'}>
          <button
            className={page === 'store' ? 'nav-link active' : 'nav-link'}
            onClick={() => {
              setPage('store');
              setMobileOpen(false);
            }}
          >
            Store
          </button>
        </nav>
        <div className="top-actions">
          <button className="icon-btn" aria-label="Account">
            <CircleUserRound size={19} />
          </button>
          <button className="bag-btn" onClick={() => setCartOpen(true)}>
            <ShoppingBag size={17} />
            <span>Bag</span>
            <b>{count}</b>
          </button>
        </div>
      </header>
      {page === 'store' ? (
        <main>
          <section className="hero">
            <div className="hero-copy">
              <span className="eyebrow">THE TWILIGHT EXPERIENCE</span>
              <h1>
                Make your
                <br />
                <em>mark.</em>
              </h1>
              <p>
                Discover ranks, currency and exclusive items crafted for your
                next adventure.
              </p>
              <button
                className="primary-btn"
                onClick={() =>
                  document
                    .getElementById('catalog')
                    ?.scrollIntoView({ behavior: 'smooth' })
                }
              >                Explore collection <ArrowRight size={16} />
              </button>
            </div>
            <div className="hero-art">
              <div className="hero-orbit orbit-one" />
              <div className="hero-orbit orbit-two" />              <div className="hero-glow" />              <Store size={132} strokeWidth={0.8} />
            </div>
            <div className="hero-index">
              01 <span /> 04
            </div>
          </section>
          <section className="catalog section-wrap" id="catalog">
            <div className="section-heading">
              <div>
                <span className="eyebrow">CURATED FOR YOU</span>
                <h2>The collection</h2>
              </div>
              <label className="search-box">
                <Search size={16} />
                <input
                  value={query}
                  onChange={e => setQuery(e.target.value)}
                  placeholder="Search products"
                />
              </label>
            </div>
            <div className="catalog-tools">
              <div className="filters">
                {categories.map(c => (
                  <button
                    key={c}
                    className={
                      category === c ? 'filter active-filter' : 'filter'
                    }
                    onClick={() => setCategory(c)}
                  >
                    {c}
                  </button>
                ))}
              </div>
              <span className="result-count">{filtered.length} PRODUCTS</span>
            </div>
            <div className="product-grid">
              {filtered.map((p, i) => (
                <article className="product-card" key={p.id}>
                  <div className="product-image">
                    <img src={p.image} alt={p.name} />
                    {p.featured && (
                      <span className="product-tag">FEATURED</span>
                    )}
                    <button
                      className="quick-add"
                      onClick={() => add(p)}
                      aria-label={'Add ' + p.name}
                    >
                      <Plus size={18} />
                    </button>
                  </div>
                  <div className="product-meta">
                    <span>{p.category}</span>
                    <span>{String(i + 1).padStart(2, '0')}</span>
                  </div>
                  <div className="product-bottom">
                    <div>
                      <h3>{p.name}</h3>
                      <p>{p.description}</p>
                    </div>
                    <strong>{money(p.price)}</strong>
                  </div>
                </article>
              ))}
            </div>
            {filtered.length === 0 && (
              <div className="empty-state">No products match that search.</div>
            )}
          </section>
          <section className="service-strip">
            <div>
              <Package />
              <strong>Instant delivery</strong>
              <span>Automated after payment confirmation</span>
            </div>
            <div>
              <CreditCard />
              <strong>Secure checkout</strong>
              <span>Protected payment processing</span>
            </div>
            <div>
              <Check />
              <strong>Owner managed</strong>
              <span>Products and pricing in one place</span>
            </div>
          </section>
        </main>
      ) : (
        <main className="admin-wrap">
          {adminChecking ? <div className="admin-login-card"><span className="eyebrow">TWILIGHT / AUTH</span><h1>Checking session</h1><p>Verifying administrator access…</p></div> : !adminAuthenticated ? <form className="admin-login-card" onSubmit={adminLogin}><span className="eyebrow">RESTRICTED AREA · SECRET ADMIN</span><h1>Admin sign in</h1><p>Authorized store operators only. Sign in with your configured administrator account.</p><label>Username or email<input autoComplete="username" value={adminUsername} onChange={e => setAdminUsername(e.target.value)} placeholder="Administrator username" required /></label><label>Password<input type="password" autoComplete="current-password" value={adminPassword} onChange={e => setAdminPassword(e.target.value)} placeholder="Password" required /></label><button className="primary-btn" type="submit" disabled={adminChecking}>Sign in <ArrowRight size={16}/></button>{!API_URL && <small className="admin-api-warning">API endpoint: same-origin Rust API proxy.</small>}</form> : <>
          <div className="admin-title">
            <div>
              <span className="eyebrow">STORE MANAGEMENT</span>
              <h1>Dashboard</h1>
              <p>Manage your catalog and store availability.</p>
            </div>
            <button className="secondary-btn admin-logout" onClick={adminLogout}>Sign out</button>
          </div>
          <div className="stats-grid">
            <div className="stat-card">
              <span>PRODUCTS</span>
              <strong>{products.length}</strong>
              <small>In current catalog</small>
            </div>
            <div className="stat-card">
              <span>CART ITEMS</span>
              <strong>{count}</strong>
              <small>Current preview session</small>
            </div>
            <div className="stat-card">
              <span>CART VALUE</span>
              <strong>{money(total)}</strong>
              <small>Not yet paid</small>
            </div>
          </div>
          <div className="admin-panel">
            <div className="panel-heading">
              <div>
                <h2>Products</h2>
                <p>Catalog entries shown in the storefront.</p>
              </div>
              <Store size={20} />
            </div>
            <form className="add-product product-editor" onSubmit={addProduct}>
              <label>Product name<input value={newName} onChange={e => setNewName(e.target.value)} placeholder="e.g. Lunar Rank" maxLength={100} required /></label>
              <label>Price (PHP)<input value={newPrice} onChange={e => setNewPrice(e.target.value)} type="number" min="1" step="0.01" placeholder="249.00" required /></label>
              <label>Category<select value={newCategory} onChange={e => setNewCategory(e.target.value)}><option>Ranks</option><option>Currency</option><option>Items</option><option>Cosmetics</option><option>Bundles</option></select></label>
              <label className="product-description-field">Description<textarea value={newDescription} onChange={e => setNewDescription(e.target.value)} placeholder="Describe what the customer receives…" rows={3} maxLength={1000} required /></label>
              <button className="primary-btn" disabled={savingProduct} type="submit">{savingProduct ? 'Saving…' : 'Create product'} <Plus size={15} /></button>
            </form>
            <div className="admin-list">
              {products.map(p => (
                <div className="admin-row" key={p.id}>
                  <img src={p.image} alt="" />
                  <div>
                    <strong>{p.name}</strong>
                    <span>
                      {p.category} · {p.id}
                    </span>
                  </div>
                  <b>{money(p.price)}</b>
                  <button
                    className="icon-btn danger"                    onClick={() => deleteProduct(p.id)}
                    aria-label={'Remove ' + p.name}
                  >
                    <X size={16} />
                  </button>
                </div>
              ))}
            </div>
          </div>
          <div className="admin-panel">
            <div className="panel-heading">              <div>
                <h2>Payment configuration</h2>
                <p>Provider setup is server-side and requires credentials.</p>
              </div>
              <Settings size={20} />
            </div>
            <div className="provider-row">
              <span>GCash</span>
              <small>PayMongo · Requires merchant activation</small>
              <span className="setup-state">Not configured</span>
            </div>
            <div className="provider-row">
              <span>Maya</span>
              <small>PayMongo · Requires merchant activation</small>
              <span className="setup-state">Not configured</span>
            </div>
            <div className="provider-row">
              <span>PayPal</span>
              <small>PayPal Orders API</small>
              <span className="setup-state">Not configured</span>
            </div>
          </div>
          </>}
        </main>
      )}
      <footer className="footer">        <span>© {new Date().getFullYear()} TWILIGHT STORE</span>
        <span>BUILT FOR THE NEXT ADVENTURE</span>
      </footer>
      {cartOpen && (
        <div className="overlay" onClick={() => setCartOpen(false)}>
          <aside className="drawer" onClick={e => e.stopPropagation()}>
            <div className="drawer-head">
              <div>
                <span className="eyebrow">YOUR SELECTION</span>
                <h2>
                  Your bag <small>({count})</small>
                </h2>
              </div>
              <button
                className="icon-btn"
                onClick={() => setCartOpen(false)}
                aria-label="Close bag"
              >
                <X />
              </button>
            </div>
            {cart.length === 0 ? (
              <div className="empty-state">Your bag is empty.</div>
            ) : (
              <>
                <div className="cart-lines">
                  {cart.map(l => (
                    <div className="cart-line" key={l.product.id}>
                      <img src={l.product.image} alt="" />
                      <div className="cart-info">
                        <strong>{l.product.name}</strong>
                        <span>{money(l.product.price)}</span>
                        <div className="quantity">
                          <button
                            onClick={() => change(l.product.id, -1)}
                            aria-label="Decrease quantity"
                          >
                            <Minus size={13} />
                          </button>
                          <span>{l.quantity}</span>
                          <button
                            onClick={() => change(l.product.id, 1)}
                            aria-label="Increase quantity"
                          >
                            <Plus size={13} />
                          </button>
                        </div>
                      </div>
                      <b>{money(l.product.price * l.quantity)}</b>
                    </div>
                  ))}
                </div>
                <div className="drawer-total">
                  <span>Subtotal</span>
                  <strong>{money(total)}</strong>
                </div>
                <button
                  className="primary-btn checkout-btn"
                  onClick={() => {
                    setCartOpen(false);
                    setCheckoutOpen(true);
                  }}
                >
                  Continue to checkout <ArrowRight size={16} />
                </button>
              </>
            )}
          </aside>
        </div>
      )}
      {checkoutOpen && (
        <div className="overlay" onClick={() => setCheckoutOpen(false)}>
          <section
            className="checkout-modal"
            onClick={e => e.stopPropagation()}
          >
            <div className="drawer-head">
              <div>
                <span className="eyebrow">SECURE CHECKOUT</span>
                <h2>Payment method</h2>
              </div>
              <button
                className="icon-btn"
                onClick={() => setCheckoutOpen(false)}
                aria-label="Close checkout"
              >
                <X />
              </button>
            </div>
            <p className="checkout-note">
              Your order will be created securely by the Twilight Store API.
              Payment is only confirmed after the provider verifies the
              transaction.
            </p>
            <label className="player-field">
              <span>Minecraft username</span>
              <input
                value={playerName}
                onChange={e => setPlayerName(e.target.value)}
                placeholder="Enter your in-game username"
                required
              />
            </label>
            {[
              ['GCash', 'gcash'],
              ['Maya', 'maya'],
              ['PayPal', 'paypal'],
            ].map(([label, method]) => (
              <button
                className="payment-choice"
                key={method}
                disabled={checkingOut || !apiAvailable}
                onClick={() => startCheckout(method)}
              >
                <span>{label}</span>
                <span>
                  {checkingOut ? 'Connecting…' : 'Continue'}{' '}
                  <ArrowRight size={15} />
                </span>
              </button>
            ))}
            {!apiAvailable && (
              <p className="checkout-note">
                Store API is offline. Start the Rust server to enable checkout.
              </p>
            )}
            <div className="drawer-total">
              <span>Total</span>
              <strong>{money(total)}</strong>
            </div>
            <button
              className="secondary-btn"
              onClick={() => setCheckoutOpen(false)}
            >
              Back to store
            </button>
          </section>
        </div>
      )}
      {notice && <div className="toast">{notice}</div>}
    </div>
  );
}
