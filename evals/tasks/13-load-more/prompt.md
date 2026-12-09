Build a `Posts` screen for our blog API. `GET https://api.example.com/posts?page=1` answers:

```json
{ "posts": [{ "id": 1, "title": "Hello" }], "hasMore": true }
```

Show page 1's titles. At the bottom, a "Load more" button fetches the next page and adds its posts under the others. When a page says `"hasMore": false`, hide the button and show "That's everything". Canned pages are in `mocks/`.
