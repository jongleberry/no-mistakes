<?php
namespace App;
interface Event {}
interface Specific extends Event {}
final class Work implements Specific {}
final class Missing {}
