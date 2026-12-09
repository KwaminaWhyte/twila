Make a `Products` screen that loads `GET https://api.example.com/products`. It answers a JSON array like:

```json
[{ "id": 1, "name": "Shea butter", "price": 45.0 }]
```

- While loading: a spinner with "Loading products…"
- Loaded: one row per product with its name and its price with two decimals ("45.00")
- Empty array: "No products yet"
- Failed (server error or offline): "Couldn't load products" and a "Try again" button that loads again

There are canned answers in `mocks/`.
