# Logos bundled with Golden

Golden draws a small round logo beside accounts, bills, subscriptions and merchants
(`apps/desktop/src/lib/Logo.svelte`). Three sources, in this order:

1. **Plaid** (only with a connected bank): the bank's logo and colour from Plaid's institution
   data, which Plaid provides for display in apps that use it.
2. **Company logos** (opt-in, off by default, listed on Connections, ends Private mode): the icon
   each company's own website publishes, fetched on this computer and kept there. Golden
   redistributes nothing.
3. **Bundled marks** (below), then the company's initial in its brand colour, then initials in a
   colour picked from the name.

## Bundled marks (Simple Icons)

The drawings below come from [Simple Icons](https://simpleicons.org) v16.41.0 (`npm simple-icons`),
released under CC0 1.0. None of these icons has its own licence entry in Simple Icons' data.
**The trademarks still belong to each company.** Simple Icons' disclaimer asks users to get the
right permissions and follow each brand's guidelines. Golden uses each mark only to identify that
company's own account, bill or charge for the person who uses it (nominative use), never to suggest
endorsement. Howard chose to bundle them on 2026-12-16. **A lawyer should review this list before
a release that includes it.** To drop a mark, delete its `icon` field in
`apps/desktop/src/lib/brands.json`.

Left out on purpose: "Max" and "Spectrum" (the Simple Icons entries with those names are
different companies).

| Golden name | Simple Icons title | Source Simple Icons lists |
| --- | --- | --- |
| Chase | Chase | https://commons.wikimedia.org/wiki/File:Chase_logo_2007.svg |
| Bank of America | Bank of America | https://www.bankofamerica.com |
| Wells Fargo | Wells Fargo | https://www.wellsfargo.com/about |
| American Express | American Express | https://commons.wikimedia.org/wiki/File:American_Express_logo_(2018).svg |
| Discover | Discover | https://www.discovernetwork.com/en-us/business-resources/free-signage-logos |
| Barclays | Barclays | https://home.barclays |
| Apple Card | Apple | https://www.apple.com |
| Robinhood | Robinhood | https://press.robinhood.com |
| Coinbase | Coinbase | https://www.coinbase.com/press |
| PayPal | PayPal | https://www.paypal.com/us |
| Venmo | Venmo | https://venmo.com/about/brand |
| Cash App | Cash App | https://cash.app/press |
| Zelle | Zelle | https://www.zellepay.com |
| National Grid | National Grid | https://www.nationalgrid.com |
| Verizon | Verizon | https://www.verizondigitalmedia.com/about/logo-usage/ |
| AT&T | AT&T | https://www.att.com |
| Netflix | Netflix | https://brand.netflix.com/en/assets/logos |
| Spotify | Spotify | https://developer.spotify.com/documentation/general/design-and-branding/#using-our-logo |
| YouTube | YouTube | https://www.youtube.com/howyoutubeworks/resources/brand-resources/#logos-icons-and-colors |
| Apple | Apple | https://www.apple.com |
| Audible | Audible | https://commons.wikimedia.org/wiki/File:Audible_logo.svg |
| Google | Google | https://partnermarketinghub.withgoogle.com |
| Dropbox | Dropbox | https://www.dropbox.com/branding |
| Paramount+ | Paramount+ | https://www.paramount.com/brand/paramount-plus |
| Target | Target | https://www.target.com |
| Starbucks | Starbucks | https://starbucks.com |
| McDonald's | McDonald's | https://www.mcdonalds.com/gb/en-gb/newsroom.html |
| DoorDash | DoorDash | https://www.doordash.com/about/ |
| Uber | Uber | https://assets.uber.com/d/k4nuxdZ8MC7E/logos/collection/151 |
| Lyft | Lyft | https://www.lyft.com/press |
| Instacart | Instacart | https://www.instacart.com/press |
| Shell | Shell | https://en.wikipedia.org/wiki/File:Shell_logo.svg |
| Airbnb | Airbnb | https://www.airbnb.com |
| Delta | Delta | https://news.delta.com/delta-air-lines-logos-brand-guidelines |
| United Airlines | United Airlines | https://www.united.com |
| Etsy | Etsy | https://www.etsy.com/uk/press |
| eBay | eBay | https://go.developer.ebay.com/logos |
| IKEA | IKEA | https://www.ikea.com |
| Peloton | Peloton | https://press.onepeloton.com/#logos |
| Anthropic | Anthropic | https://www.anthropic.com |
