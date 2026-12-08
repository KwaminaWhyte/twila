Add a `Feedback` screen:

- Five buttons "1" to "5" to rate us. When one is picked, show "Your rating: 4".
- A multi-line text box with the placeholder "Tell us more".
- A "Send" button, disabled until a rating is picked.

Send posts `{"rating": 4, "comment": "..."}` to `https://api.example.com/feedback`. On success, replace the form with "Thanks for your feedback!". If it fails, keep the form and show "Couldn't send. Try again.". Canned answers are in `mocks/`.
