<?php

Route::resource('photos.comments', PhotoCommentController::class)
    ->names(['index' => 'photo\'s']);
Route::resource('widgets', WidgetController::class)->only(['show']);

Route::resource(
    controller: DocumentController::class,
    name: 'documents',
);
Route::resource(name: 'dynamic', controller: DocumentController::class, options: $options);
Route::resource(name: 'computed', controller: DocumentController::class, options: [] + $options);
Route::resource(name: 'empty-options', controller: DocumentController::class, options: []);
Route::apiResource(
    name: 'reports',
    controller: ReportController::class,
    options: ['label' => 'team\'s reports', 'only' => ['index']],
);
Route::resource(
    name: 'contradictory',
    controller: DocumentController::class,
    only: ['index'],
    except: ['index'],
);

Route::apiResources([
    'archives' => ArchiveController::class,
    'exports' => ExportController::class,
]);
Route::apiResources([
    'ignored-bulk' => ArchiveController::class,
    __DIR__ . '/computed' => ExportController::class,
]);
Route::apiResources([
    'ignored-controller' => ExportController::class . 'Suffix',
]);
