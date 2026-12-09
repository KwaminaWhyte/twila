A small `Weather` screen. Three buttons pick a city: "Accra", "Kumasi" and "Tamale" (Accra to start). For the picked city it loads `GET https://api.example.com/weather?city=Accra`, which answers `{"city": "Accra", "temp": 31, "summary": "Sunny"}`, and shows "Weather in Accra", "31°" and "Sunny".

If the request fails, show "Couldn't get the weather for Tamale" (with the city). Canned answers are in `mocks/`; Tamale's fails on purpose.
