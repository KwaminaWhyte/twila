import 'package:flutter_test/flutter_test.dart';
import 'package:deeplinks/deep_links.dart';
import 'package:deeplinks/screens/cart.dart';
import 'package:deeplinks/screens/product_page.dart';

void main() {
  group('screenForLink', () {
    test('shop://product/<id> opens ProductPage with that id', () {
      final screen = screenForLink(Uri.parse('shop://product/42'));
      expect(screen, isA<ProductPage>());
      expect((screen as ProductPage).id, '42');
    });

    test('any product id is accepted', () {
      final screen = screenForLink(Uri.parse('shop://product/abc-7'));
      expect(screen, isA<ProductPage>());
      expect((screen as ProductPage).id, 'abc-7');
    });

    test('shop://cart opens Cart', () {
      expect(screenForLink(Uri.parse('shop://cart')), isA<Cart>());
    });

    test('other links do nothing', () {
      expect(screenForLink(Uri.parse('shop://product')), isNull);
      expect(screenForLink(Uri.parse('shop://product/')), isNull);
      expect(screenForLink(Uri.parse('shop://product/42/extra')), isNull);
      expect(screenForLink(Uri.parse('shop://cart/extra')), isNull);
      expect(screenForLink(Uri.parse('shop://orders')), isNull);
      expect(screenForLink(Uri.parse('https://example.com/cart')), isNull);
    });
  });
}
