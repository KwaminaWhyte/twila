import 'package:material_ui/material_ui.dart';

import '../favourites_store.dart';
import '../product.dart';
import 'favourites.dart';

class Catalog extends StatefulWidget {
  const Catalog({super.key});

  @override
  State<Catalog> createState() => _CatalogState();
}

class _CatalogState extends State<Catalog> {
  Set<String> _favouriteIds = {};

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

  void _toggleFavourite(Product product) {
    final updated = Set<String>.from(_favouriteIds);
    if (!updated.remove(product.id)) {
      updated.add(product.id);
    }
    setState(() {
      _favouriteIds = updated;
    });
    saveFavouriteIds(updated);
  }

  void _openFavourites() {
    Navigator.of(context).push(
      MaterialPageRoute(builder: (_) => const Favourites()),
    );
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: const Text('Catalog')),
      body: Column(
        children: [
          Padding(
            padding: const EdgeInsets.all(16),
            child: ElevatedButton(
              onPressed: _openFavourites,
              child: Text('Favourites (${_favouriteIds.length})'),
            ),
          ),
          Expanded(
            child: ListView(
              children: [
                for (final product in products)
                  ListTile(
                    title: Text(product.name),
                    trailing: _favouriteIds.contains(product.id)
                        ? const Icon(Icons.favorite, color: Colors.red)
                        : null,
                    onTap: () => _toggleFavourite(product),
                  ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}
