import 'dart:async';

import 'package:app_links/app_links.dart';
import 'package:material_ui/material_ui.dart';

import 'screens/cart.dart';
import 'screens/product_page.dart';

/// The URL scheme this app answers to, e.g. `shop://cart`.
const String shopScheme = 'shop';

/// Returns the screen that [uri] opens, or null if the link should do nothing.
///
/// Supported links:
///  * `shop://product/<id>` opens [ProductPage] for any id.
///  * `shop://cart` opens [Cart].
Widget? screenForLink(Uri uri) {
  if (uri.scheme != shopScheme) return null;

  final segments = uri.pathSegments;

  if (uri.host == 'product' &&
      segments.length == 1 &&
      segments.first.isNotEmpty) {
    return ProductPage(id: segments.first);
  }

  if (uri.host == 'cart' && segments.isEmpty) {
    return const Cart();
  }

  return null;
}

/// Opens shop links on top of [child].
///
/// Handles the link that launched the app (cold start) as well as links that
/// arrive while the app is already running.
class DeepLinkHandler extends StatefulWidget {
  const DeepLinkHandler({super.key, required this.child});

  final Widget child;

  @override
  State<DeepLinkHandler> createState() => _DeepLinkHandlerState();
}

class _DeepLinkHandlerState extends State<DeepLinkHandler> {
  final AppLinks _appLinks = AppLinks();
  StreamSubscription<Uri>? _subscription;

  @override
  void initState() {
    super.initState();

    _appLinks.getInitialLink().then(_open).catchError((Object error) {
      debugPrint('Could not read the launch link: $error');
    });

    _subscription = _appLinks.uriLinkStream.listen(
      _open,
      onError: (Object error) {
        debugPrint('Could not receive a link: $error');
      },
    );
  }

  void _open(Uri? uri) {
    if (uri == null || !mounted) return;

    final screen = screenForLink(uri);
    if (screen == null) return;

    Navigator.of(context).push(MaterialPageRoute(builder: (_) => screen));
  }

  @override
  void dispose() {
    _subscription?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return widget.child;
  }
}
