Make a `Rates` screen that shows exchange rates from `GET https://api.example.com/rates`, which answers:

```json
{ "updated": "09:00", "rates": [{ "code": "USD", "rate": 11.4 }] }
```

Show them as a list, one row per currency like "USD 11.40", and "Updated 09:00" above the list. Pulling the list down fetches the rates again. Canned answers are in `mocks/`.
