Add a `Comments` screen for post 7. It loads `GET https://api.example.com/posts/7/comments`, an array of `{"author": "Kofi", "text": "Great post"}`, and shows each as the author's name with the text under it.

At the bottom, a field with the placeholder "Add a comment" and a "Post" button (disabled while the field is empty). Post sends `{"text": "..."}` to `POST https://api.example.com/posts/7/comments`; the server answers with the saved comment, which goes at the end of the list, and the field empties. Canned answers are in `mocks/`.
