Market prices screen, `Prices`. Load `GET https://api.example.com/prices`, an array of `{"item": "Rice 5kg", "price": 95.0}`, and show rows like "Rice 5kg: 95.00".

People often open it with no signal, so keep the last prices on the phone and show them at once on the next launch, even offline. While the phone is offline, show a line "Offline: showing saved prices" above the list; hide it when the connection is back. Canned answers are in `mocks/`.
