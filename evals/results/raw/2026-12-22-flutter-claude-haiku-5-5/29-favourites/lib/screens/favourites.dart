import 'package:material_ui/material_ui.dart';

import '../favourites_store.dart';
import '../product.dart';

class Favourites extends StatefulWidget {
  const Favourites({super.key});

  @override
  State<Favourites> createState() => _FavouritesState();
}

class _FavouritesState extends State<Favourites> {
  Set<String>? _favouriteIds;

  @override
  void initState() {
    super.initState();
    _loadFavourites();
  }

  Future<void> _loadFavourites() async {
    final ids = await loadFavouriteIds();
    if (!mounted) return;
    setState(() {
      _favouriteIds = ids;
    });
  }

  @override
  Widget build(BuildContext context) {
    final ids = _favouriteIds;
    final favourites = [
      for (final product in products)
        if (ids != null && ids.contains(product.id)) product,
    ];

    return Scaffold(
      appBar: AppBar(title: const Text('Favourites')),
      body: ids == null
          ? const SizedBox.shrink()
          : favourites.isEmpty
              ? const Center(child: Text('No favourites yet'))
              : ListView(
                  children: [
                    for (final product in favourites)
                      ListTile(title: Text(product.name)),
                  ],
                ),
    );
  }
}
