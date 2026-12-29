import 'dart:js_interop';
import 'dart:js_interop_unsafe';

import 'package:flutter_rust_bridge/src/platform_types/_web.dart';
import 'package:meta/meta.dart';

/// {@macro flutter_rust_bridge.internal}
class DroppableBase {}

/// {@macro flutter_rust_bridge.internal}
typedef CrossPlatformFinalizerArg = void Function(PlatformPointer);

/// {@macro flutter_rust_bridge.internal}
extension type CrossPlatformFinalizer._(Finalizer<PlatformPointer> _)
    implements Finalizer<PlatformPointer> {
  /// {@macro flutter_rust_bridge.internal}
  CrossPlatformFinalizer(
    CrossPlatformFinalizerArg release, {
    @visibleForTesting JSAny? Function() currentPage = _currentPage,
  }) : this._(Finalizer(_releaseInOwnPage(release, currentPage)));

  /// {@macro flutter_rust_bridge.internal}
  void attachCrossPlatform(
    Object value,
    PlatformPointer finalizationToken, {
    Object? detach,
    int? externalSizeOnNative,
  }) => attach(value, finalizationToken, detach: detach);
}

/// Makes [release] do nothing once another page has replaced the current one.
///
/// Chrome can still run the finalizers of a page then. But `window` is the new
/// page's by that time, so [release] would find the module of the new page there,
/// and take an object of the old page for one of the new page.
CrossPlatformFinalizerArg _releaseInOwnPage(
  CrossPlatformFinalizerArg release,
  JSAny? Function() currentPage,
) {
  final page = currentPage();
  return (ptr) {
    if (currentPage().strictEquals(page).toDart) release(ptr);
  };
}

/// The document in the window. A worker has none, and no page can replace it.
JSAny? _currentPage() => globalContext['document'];
